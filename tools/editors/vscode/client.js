// A small client of the Language Server Protocol for `rharbour lsp`. It does
// just what the server offers, so the extension needs no npm packages.
const vscode = require("vscode");
const { spawn } = require("child_process");

const SELECTOR = [{ language: "rharbour" }, { language: "harbour" }];
const CAPABILITIES = {
  textDocument: { completion: { completionItem: { snippetSupport: true } } },
  workspace: { didChangeWatchedFiles: { dynamicRegistration: false } },
};

const position = (p) => new vscode.Position(p.line, p.character);
const range = (r) => new vscode.Range(position(r.start), position(r.end));
const location = (l) => new vscode.Location(vscode.Uri.parse(l.uri), range(l.range));
const place = (document, at) => ({
  textDocument: { uri: document.uri.toString() },
  position: { line: at.line, character: at.character },
});
const isOurs = (document) => vscode.languages.match(SELECTOR, document) > 0;

class Client {
  constructor(program, options, log) {
    this.log = log;
    this.nextId = 1;
    this.waiting = new Map();
    this.buffer = Buffer.alloc(0);
    this.disposables = [];
    this.stopped = false;
    this.problems = vscode.languages.createDiagnosticCollection("rharbour");
    this.disposables.push(this.problems);
    const folders = vscode.workspace.workspaceFolders || [];
    this.process = spawn(program, ["lsp"], { cwd: folders.length ? folders[0].uri.fsPath : undefined });
    this.process.on("error", (error) => {
      this.end();
      vscode.window.showErrorMessage(
        `rHarbour: cannot start ${program} (${error.message}). Set rharbour.path to the full path of rharbour.`,
      );
    });
    this.process.on("exit", (code) => {
      if (!this.stopped) {
        this.log.appendLine(`rharbour lsp ended with code ${code}`);
      }
      this.end();
    });
    this.process.stdin.on("error", () => {});
    this.process.stderr.on("data", (data) => this.log.append(data.toString()));
    this.process.stdout.on("data", (data) => this.receive(data));
    this.ready = this.request("initialize", {
      processId: process.pid,
      rootUri: folders.length ? folders[0].uri.toString() : null,
      workspaceFolders: folders.map((f) => ({ uri: f.uri.toString(), name: f.name })),
      initializationOptions: options,
      capabilities: CAPABILITIES,
    }).then((result) => {
      this.notify("initialized", {});
      this.register(result.capabilities);
    });
    this.ready.catch((error) => this.log.appendLine(String(error)));
  }

  // ----- messages

  send(message) {
    if (this.stopped) {
      return;
    }
    const body = Buffer.from(JSON.stringify({ jsonrpc: "2.0", ...message }), "utf8");
    this.process.stdin.write(`Content-Length: ${body.length}\r\n\r\n`);
    this.process.stdin.write(body);
  }

  notify(method, params) {
    this.send({ method, params });
  }

  request(method, params) {
    if (this.stopped) {
      return Promise.resolve(null);
    }
    const id = this.nextId++;
    return new Promise((resolve, reject) => {
      this.waiting.set(id, { resolve, reject });
      this.send({ id, method, params });
    });
  }

  receive(data) {
    this.buffer = Buffer.concat([this.buffer, data]);
    for (;;) {
      const end = this.buffer.indexOf("\r\n\r\n");
      if (end < 0) {
        return;
      }
      const length = Number(/Content-Length: *(\d+)/i.exec(this.buffer.toString("ascii", 0, end))[1]);
      if (this.buffer.length < end + 4 + length) {
        return;
      }
      const message = JSON.parse(this.buffer.toString("utf8", end + 4, end + 4 + length));
      this.buffer = this.buffer.subarray(end + 4 + length);
      this.handle(message);
    }
  }

  handle(message) {
    if (message.method === "textDocument/publishDiagnostics") {
      this.showProblems(message.params);
    } else if (message.method === "window/logMessage") {
      this.log.appendLine(message.params.message);
    } else if (!message.method && this.waiting.has(message.id)) {
      const { resolve, reject } = this.waiting.get(message.id);
      this.waiting.delete(message.id);
      if (message.error) {
        reject(new Error(message.error.message));
      } else {
        resolve(message.result);
      }
    }
  }

  showProblems({ uri, diagnostics }) {
    const items = diagnostics.map((d) => {
      const item = new vscode.Diagnostic(range(d.range), d.message, d.severity - 1);
      item.code = d.code;
      item.source = d.source;
      item.relatedInformation = (d.relatedInformation || []).map(
        (r) => new vscode.DiagnosticRelatedInformation(location(r.location), r.message),
      );
      return item;
    });
    this.problems.set(vscode.Uri.parse(uri), items);
  }

  // ----- documents and features

  register(capabilities) {
    const { languages, workspace } = vscode;
    const open = (document) => {
      if (isOurs(document)) {
        const { uri, languageId, version } = document;
        this.notify("textDocument/didOpen", {
          textDocument: { uri: uri.toString(), languageId, version, text: document.getText() },
        });
      }
    };
    const watcher = workspace.createFileSystemWatcher("**/*.{prg,PRG,ch,CH,hbp,hbm,hbc}");
    const changed = (type) => (uri) =>
      this.notify("workspace/didChangeWatchedFiles", { changes: [{ uri: uri.toString(), type }] });
    const ask = (method, params, convert) =>
      this.request(method, params).then((result) => (result ? convert(result) : null));
    this.disposables.push(
      watcher,
      watcher.onDidCreate(changed(1)),
      watcher.onDidChange(changed(2)),
      watcher.onDidDelete(changed(3)),
      workspace.onDidOpenTextDocument(open),
      workspace.onDidChangeTextDocument(({ document, contentChanges }) => {
        if (isOurs(document) && contentChanges.length) {
          this.notify("textDocument/didChange", {
            textDocument: { uri: document.uri.toString(), version: document.version },
            contentChanges: [{ text: document.getText() }],
          });
        }
      }),
      workspace.onDidSaveTextDocument((document) => {
        if (isOurs(document)) {
          this.notify("textDocument/didSave", { textDocument: { uri: document.uri.toString() } });
        }
      }),
      workspace.onDidCloseTextDocument((document) => {
        if (isOurs(document)) {
          this.notify("textDocument/didClose", { textDocument: { uri: document.uri.toString() } });
        }
      }),
      languages.registerCompletionItemProvider(
        SELECTOR,
        {
          provideCompletionItems: (document, at) =>
            ask("textDocument/completion", place(document, at), (list) => ({
              isIncomplete: list.isIncomplete,
              items: list.items.map((i) => {
                const item = new vscode.CompletionItem(i.label, i.kind - 1);
                const text = i.textEdit.newText;
                item.insertText = i.insertTextFormat === 2 ? new vscode.SnippetString(text) : text;
                item.range = range(i.textEdit.range);
                item.sortText = i.sortText;
                item.filterText = i.filterText;
                item.detail = i.detail;
                item.documentation = i.documentation;
                if (text.endsWith("( $0 )")) {
                  item.command = { command: "editor.action.triggerParameterHints", title: "" };
                }
                return item;
              }),
            })),
        },
        ...capabilities.completionProvider.triggerCharacters,
      ),
      languages.registerSignatureHelpProvider(
        SELECTOR,
        {
          provideSignatureHelp: (document, at) =>
            ask("textDocument/signatureHelp", place(document, at), (result) => {
              const help = new vscode.SignatureHelp();
              help.activeSignature = result.activeSignature;
              help.activeParameter = result.activeParameter;
              help.signatures = result.signatures.map((s) => {
                const signature = new vscode.SignatureInformation(s.label, s.documentation);
                signature.parameters = s.parameters.map((p) => new vscode.ParameterInformation(p.label));
                signature.activeParameter = s.activeParameter;
                return signature;
              });
              return help;
            }),
        },
        ...capabilities.signatureHelpProvider.triggerCharacters,
      ),
      languages.registerHoverProvider(SELECTOR, {
        provideHover: (document, at) =>
          ask(
            "textDocument/hover",
            place(document, at),
            (h) => new vscode.Hover(new vscode.MarkdownString(h.contents.value), h.range && range(h.range)),
          ),
      }),
      languages.registerDefinitionProvider(SELECTOR, {
        provideDefinition: (document, at) =>
          ask("textDocument/definition", place(document, at), (list) => list.map(location)),
      }),
      languages.registerReferenceProvider(SELECTOR, {
        provideReferences: (document, at, context) =>
          ask("textDocument/references", { ...place(document, at), context }, (list) => list.map(location)),
      }),
      languages.registerDocumentHighlightProvider(SELECTOR, {
        provideDocumentHighlights: (document, at) =>
          ask("textDocument/documentHighlight", place(document, at), (list) =>
            list.map((h) => new vscode.DocumentHighlight(range(h.range))),
          ),
      }),
      languages.registerDocumentSymbolProvider(SELECTOR, {
        provideDocumentSymbols: (document) => {
          const symbol = (s) => {
            const item = new vscode.DocumentSymbol(
              s.name, s.detail || "", s.kind - 1, range(s.range), range(s.selectionRange),
            );
            item.children = (s.children || []).map(symbol);
            return item;
          };
          const params = { textDocument: { uri: document.uri.toString() } };
          return ask("textDocument/documentSymbol", params, (list) => list.map(symbol));
        },
      }),
      languages.registerWorkspaceSymbolProvider({
        provideWorkspaceSymbols: (query) =>
          ask("workspace/symbol", { query }, (list) =>
            list.map((s) => new vscode.SymbolInformation(s.name, s.kind - 1, "", location(s.location))),
          ),
      }),
    );
    workspace.textDocuments.forEach(open);
  }

  /** Forgets what waits for the server. */
  end() {
    this.stopped = true;
    for (const { resolve } of this.waiting.values()) {
      resolve(null);
    }
    this.waiting.clear();
    this.disposables.splice(0).forEach((d) => d.dispose());
  }

  /** Ends the server, by force when it does not answer. */
  async dispose() {
    if (this.stopped) {
      return;
    }
    const timer = setTimeout(() => this.process.kill(), 2000);
    this.process.once("exit", () => clearTimeout(timer));
    await this.request("shutdown", null).catch(() => {});
    this.notify("exit", null);
    this.end();
  }
}

module.exports = { Client };
