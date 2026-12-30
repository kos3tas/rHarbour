//! TLS client connections over sockets of `inet` (the crate rustls with
//! the Mozilla root certificates of webpki-roots).
//!
//! The certificate of the server is checked by default. Harbour (hbssl
//! with OpenSSL) does not check it unless the program asks for it, so
//! `hb_inetSSLVerify(.F.)`/[`set_verify`] turns the check off for servers
//! with their own certificates.

use crate::inet::Secure;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{ClientConfig, ClientConnection, DigitallySignedStruct, RootCertStore, SignatureScheme, StreamOwned};
use std::cell::Cell;
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::sync::{Arc, OnceLock};

static VERIFY: crate::threads::Table<Cell<bool>> =
    crate::threads::Table::new("tls", || Cell::new(true));

/// Whether new connections check the certificate of the server; returns
/// the setting before the change.
pub fn set_verify(on: Option<bool>) -> bool {
    VERIFY.with(|v| {
        let old = v.get();
        if let Some(on) = on {
            v.set(on);
        }
        old
    })
}

/// The cryptography of ring: it builds with a plain C compiler on every
/// system (aws-lc-rs, the default of rustls, needs more tools). rustls
/// marks it deprecated only because it lacks post-quantum key exchange.
#[allow(deprecated)]
fn provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

fn config(verify: bool) -> Arc<ClientConfig> {
    static CHECKED: OnceLock<Arc<ClientConfig>> = OnceLock::new();
    static UNCHECKED: OnceLock<Arc<ClientConfig>> = OnceLock::new();
    let build = |verify: bool| {
        let builder = ClientConfig::builder_with_provider(provider())
            .with_safe_default_protocol_versions()
            .expect("TLS versions of ring");
        let config = if verify {
            let roots = RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
            builder.with_root_certificates(roots).with_no_client_auth()
        } else {
            builder
                .dangerous()
                .with_custom_certificate_verifier(Arc::new(NoVerify(provider())))
                .with_no_client_auth()
        };
        Arc::new(config)
    };
    if verify {
        CHECKED.get_or_init(|| build(true)).clone()
    } else {
        UNCHECKED.get_or_init(|| build(false)).clone()
    }
}

/// Accepts any certificate; the signatures of the handshake are still
/// checked.
#[derive(Debug)]
struct NoVerify(Arc<rustls::crypto::CryptoProvider>);

impl ServerCertVerifier for NoVerify {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &self.0.signature_verification_algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.0.signature_verification_algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

struct Client(StreamOwned<ClientConnection, TcpStream>);

impl Read for Client {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self.0.read(buf) {
            // A server closing without close_notify: the end of the data.
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Ok(0),
            other => other,
        }
    }
}

impl Write for Client {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl Secure for Client {
    fn tcp(&self) -> &TcpStream {
        &self.0.sock
    }

    fn pending(&mut self) -> bool {
        let state = self.0.conn.process_new_packets();
        state.is_ok_and(|s| s.plaintext_bytes_to_read() > 0)
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        self.0.conn.send_close_notify();
        let _ = self.0.conn.complete_io(&mut self.0.sock);
    }
}

fn invalid(e: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, e.to_string())
}

/// Starts TLS as a client over `stream`; `host` is the name the
/// certificate must carry (and the SNI). The handshake ends before the
/// call returns, so its errors come here. `verify` checks the certificate.
pub fn client(mut stream: TcpStream, host: &str, verify: bool) -> io::Result<Box<dyn Secure>> {
    let name = ServerName::try_from(host.trim_matches(['[', ']']).to_owned()).map_err(invalid)?;
    let mut conn = ClientConnection::new(config(verify), name).map_err(invalid)?;
    while conn.is_handshaking() {
        conn.complete_io(&mut stream)?;
    }
    Ok(Box::new(Client(StreamOwned::new(conn, stream))))
}
