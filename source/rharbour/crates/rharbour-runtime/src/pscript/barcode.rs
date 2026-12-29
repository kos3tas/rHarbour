//! Barcodes of `PSBarCode()`: Code 39 and Code 128 (set B) as widths of
//! bars and spaces in modules.

/// Code 128 symbols 0 to 106: widths of bar, space, bar, space, bar,
/// space (the stop symbol has a seventh bar).
const CODE128: [&str; 107] = [
    "212222", "222122", "222221", "121223", "121322", "131222", "122213", "122312", "132212", "221213", "221312", "231212", "112232",
    "122132", "122231", "113222", "123122", "123221", "223211", "221132", "221231", "213212", "223112", "312131", "311222", "321122",
    "321221", "312212", "322112", "322211", "212123", "212321", "232121", "111323", "131123", "131321", "112313", "132113", "132311",
    "211313", "231113", "231311", "112133", "112331", "132131", "113123", "113321", "133121", "313121", "211331", "231131", "213113",
    "213311", "213131", "311123", "311321", "331121", "312113", "312311", "332111", "314111", "221411", "431111", "111224", "111422",
    "121124", "121421", "141122", "141221", "112214", "112412", "122114", "122411", "142112", "142211", "241211", "221114", "413111",
    "241112", "134111", "111242", "121142", "121241", "114212", "124112", "124211", "411212", "421112", "421211", "212141", "214121",
    "412121", "111143", "111341", "131141", "114113", "114311", "411113", "411311", "113141", "114131", "311141", "411131", "211412",
    "211214", "211232", "2331112",
];

const START_B: usize = 104;
const STOP: usize = 106;

/// Widths of Code 128 set B with its check symbol; characters outside
/// of the set (32 to 127) are left out.
pub fn code128(text: &str) -> Vec<u8> {
    let values: Vec<usize> = text
        .chars()
        .filter(|c| (' '..='\u{7F}').contains(c))
        .map(|c| c as usize - 32)
        .collect();
    let check = values
        .iter()
        .enumerate()
        .fold(START_B, |sum, (i, v)| sum + (i + 1) * v)
        % 103;
    std::iter::once(START_B)
        .chain(values)
        .chain([check, STOP])
        .flat_map(|s| CODE128[s].bytes().map(|b| b - b'0'))
        .collect()
}

/// Code 39 characters and their patterns: nine elements (bar first),
/// `1` wide.
const CODE39: [(char, &str); 44] = [
    ('0', "000110100"), ('1', "100100001"), ('2', "001100001"), ('3', "101100000"), ('4', "000110001"), ('5', "100110000"),
    ('6', "001110000"), ('7', "000100101"), ('8', "100100100"), ('9', "001100100"), ('A', "100001001"), ('B', "001001001"),
    ('C', "101001000"), ('D', "000011001"), ('E', "100011000"), ('F', "001011000"), ('G', "000001101"), ('H', "100001100"),
    ('I', "001001100"), ('J', "000011100"), ('K', "100000011"), ('L', "001000011"), ('M', "101000010"), ('N', "000010011"),
    ('O', "100010010"), ('P', "001010010"), ('Q', "000000111"), ('R', "100000110"), ('S', "001000110"), ('T', "000010110"),
    ('U', "110000001"), ('V', "011000001"), ('W', "111000000"), ('X', "010010001"), ('Y', "110010000"), ('Z', "011010000"),
    ('-', "010000101"), ('.', "110000100"), (' ', "011000100"), ('$', "010101000"), ('/', "010100010"), ('+', "010001010"),
    ('%', "000101010"), ('*', "010010100"),
];

/// Ratio of wide to narrow elements of Code 39 (as PageScript prints
/// them).
const WIDE: u8 = 2;

/// Widths of Code 39 between the start and stop characters `*`, with a
/// narrow space between the characters; unknown characters are left out.
pub fn code39(text: &str) -> Vec<u8> {
    let chars: Vec<&str> = std::iter::once('*')
        .chain(text.chars().filter(|&c| c != '*'))
        .chain(std::iter::once('*'))
        .filter_map(|c| CODE39.iter().find(|(k, _)| *k == c).map(|(_, p)| *p))
        .collect();
    let mut widths = Vec::new();
    for (i, pattern) in chars.iter().enumerate() {
        if i > 0 {
            widths.push(1);
        }
        widths.extend(pattern.bytes().map(|b| if b == b'1' { WIDE } else { 1 }));
    }
    widths
}

/// The text a barcode shows under it.
pub fn text39(text: &str) -> String {
    text.chars().filter(|&c| c != '*' && CODE39.iter().any(|(k, _)| *k == c)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code128_check() {
        // "BarCode128": start B, 10 characters, check, stop.
        let w = code128("BarCode128");
        let modules: u32 = w.iter().map(|&x| u32::from(x)).sum();
        assert_eq!(modules, 11 + 10 * 11 + 11 + 13);
        // Check of "PJJ123C" with start B: 879 mod 103 = 55.
        let values = "PJJ123C".chars().map(|c| c as usize - 32);
        let check = values.enumerate().fold(START_B, |s, (i, v)| s + (i + 1) * v) % 103;
        assert_eq!(check, 55);
    }

    #[test]
    fn code39_layout() {
        let w = code39("A1");
        assert_eq!(w.len(), 4 * 9 + 3);
        assert_eq!(&w[..9], &[1, 2, 1, 1, 2, 1, 2, 1, 1]);
        assert_eq!(text39("a-B*"), "-B");
    }
}
