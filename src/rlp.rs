//! RLP encoding for byte strings and nested lists.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    Bytes(Vec<u8>),
    List(Vec<Item>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub offset: usize,
    pub message: String,
}

impl ParseError {
    fn new(offset: usize, message: &str) -> Self {
        Self {
            offset,
            message: message.to_string(),
        }
    }
}

pub fn encode(item: &Item) -> Vec<u8> {
    match item {
        Item::Bytes(bytes) => encode_bytes(bytes),
        Item::List(items) => encode_list(items),
    }
}

fn encode_bytes(bytes: &[u8]) -> Vec<u8> {
    if bytes.len() == 1 && bytes[0] < 0x80 {
        return bytes.to_vec();
    }
    let mut out = length_prefix(bytes.len(), 0x80, 0xb7);
    out.extend_from_slice(bytes);
    out
}

fn encode_list(items: &[Item]) -> Vec<u8> {
    let payload: Vec<u8> = items.iter().flat_map(|item| encode(item)).collect();
    let mut out = length_prefix(payload.len(), 0xc0, 0xf7);
    out.extend_from_slice(&payload);
    out
}

fn length_prefix(len: usize, short_base: u8, long_base: u8) -> Vec<u8> {
    if len <= 55 {
        return vec![short_base + len as u8];
    }
    let bytes = len.to_be_bytes();
    let first = bytes.iter().position(|&b| b != 0).unwrap_or(bytes.len() - 1);
    let len_bytes = &bytes[first..];
    let mut out = Vec::with_capacity(1 + len_bytes.len());
    out.push(long_base + len_bytes.len() as u8);
    out.extend_from_slice(len_bytes);
    out
}

pub fn to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

pub fn parse(input: &str) -> Result<Item, ParseError> {
    let mut parser = Parser {
        input: input.as_bytes(),
        pos: 0,
    };
    parser.skip_ws();
    if parser.eof() {
        return Err(ParseError::new(0, "expected an expression"));
    }
    let first = parser.parse_item()?;
    parser.skip_ws();
    if parser.eof() {
        return Ok(first);
    }
    if parser.peek() != Some(b',') {
        return Err(ParseError::new(parser.pos, "expected comma or end of input"));
    }
    let mut items = vec![first];
    while parser.peek() == Some(b',') {
        parser.bump();
        parser.skip_ws();
        if parser.eof() {
            return Err(ParseError::new(parser.pos, "expected item after comma"));
        }
        items.push(parser.parse_item()?);
        parser.skip_ws();
        if parser.eof() {
            break;
        }
        if parser.peek() != Some(b',') {
            return Err(ParseError::new(parser.pos, "expected comma or end of input"));
        }
    }
    Ok(Item::List(items))
}

struct Parser<'a> {
    input: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn eof(&self) -> bool {
        self.pos >= self.input.len()
    }

    fn peek(&self) -> Option<u8> {
        self.input.get(self.pos).copied()
    }

    fn bump(&mut self) {
        self.pos += 1;
    }

    fn skip_ws(&mut self) {
        while let Some(byte) = self.peek() {
            if !byte.is_ascii_whitespace() {
                break;
            }
            self.bump();
        }
    }

    fn parse_item(&mut self) -> Result<Item, ParseError> {
        self.skip_ws();
        match self.peek() {
            Some(b'[') => self.parse_list(),
            Some(_) => self.parse_bytes(),
            None => Err(ParseError::new(self.pos, "expected item")),
        }
    }

    fn parse_list(&mut self) -> Result<Item, ParseError> {
        self.bump();
        self.skip_ws();
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.bump();
            return Ok(Item::List(items));
        }
        loop {
            items.push(self.parse_item()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.bump();
                    self.skip_ws();
                    if self.peek() == Some(b']') {
                        return Err(ParseError::new(self.pos, "trailing comma in list"));
                    }
                }
                Some(b']') => {
                    self.bump();
                    break;
                }
                Some(_) => {
                    return Err(ParseError::new(
                        self.pos,
                        "expected comma or closing bracket",
                    ));
                }
                None => return Err(ParseError::new(self.pos, "unclosed list")),
            }
        }
        Ok(Item::List(items))
    }

    fn parse_bytes(&mut self) -> Result<Item, ParseError> {
        let start = self.pos;
        while let Some(byte) = self.peek() {
            if byte == b',' || byte == b']' || byte.is_ascii_whitespace() {
                break;
            }
            self.bump();
        }
        if start == self.pos {
            return Err(ParseError::new(start, "expected hex value"));
        }
        let token = std::str::from_utf8(&self.input[start..self.pos])
            .map_err(|_| ParseError::new(start, "hex value is not valid UTF-8"))?;
        let bytes = parse_hex(token, start)?;
        Ok(Item::Bytes(bytes))
    }
}

fn parse_hex(token: &str, offset: usize) -> Result<Vec<u8>, ParseError> {
    let body = token
        .strip_prefix("0x")
        .or_else(|| token.strip_prefix("0X"))
        .ok_or_else(|| ParseError::new(offset, "hex value must start with 0x"))?;
    if body.len() % 2 != 0 {
        return Err(ParseError::new(
            offset + 2,
            "hex value must have an even number of digits",
        ));
    }
    let mut out = Vec::with_capacity(body.len() / 2);
    let bytes = body.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let high = hex_digit(bytes[i])
            .ok_or_else(|| ParseError::new(offset + 2 + i, "invalid hex digit"))?;
        let low = hex_digit(bytes[i + 1])
            .ok_or_else(|| ParseError::new(offset + 2 + i + 1, "invalid hex digit"))?;
        out.push((high << 4) | low);
        i += 2;
    }
    Ok(out)
}

fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(hex: &str) -> Item {
        let raw = parse(hex).expect("parse");
        match raw {
            Item::Bytes(value) => Item::Bytes(value),
            Item::List(_) => panic!("expected bytes"),
        }
    }

    #[test]
    fn encodes_single_low_byte() {
        assert_eq!(to_hex(&encode(&bytes("0x01"))), "01");
    }

    #[test]
    fn encodes_single_high_byte() {
        assert_eq!(to_hex(&encode(&bytes("0x80"))), "8180");
    }

    #[test]
    fn encodes_empty_bytes() {
        assert_eq!(to_hex(&encode(&bytes("0x"))), "80");
    }

    #[test]
    fn encodes_short_string() {
        assert_eq!(to_hex(&encode(&bytes("0x0102"))), "820102");
    }

    #[test]
    fn encodes_long_string() {
        let value = format!("0x{}", "ab".repeat(56));
        let encoded = to_hex(&encode(&bytes(&value)));
        assert_eq!(&encoded[..6], "b838ab");
        assert_eq!(encoded.len(), 2 + 2 + 112);
    }

    #[test]
    fn encodes_short_list() {
        let item = parse("0x01,0x02,0x03").expect("parse");
        assert_eq!(to_hex(&encode(&item)), "c3010203");
    }

    #[test]
    fn encodes_nested_list() {
        let item = parse("[0x01,0x02],0x03").expect("parse");
        assert_eq!(to_hex(&encode(&item)), "c4c2010203");
    }

    #[test]
    fn encodes_empty_list() {
        let item = parse("[]").expect("parse");
        assert_eq!(to_hex(&encode(&item)), "c0");
    }

    #[test]
    fn rejects_odd_hex() {
        let error = parse("0x1").expect_err("odd hex");
        assert_eq!(error.offset, 2);
    }

    #[test]
    fn rejects_missing_prefix() {
        let error = parse("01").expect_err("missing prefix");
        assert_eq!(error.offset, 0);
    }

    #[test]
    fn rejects_unclosed_list() {
        let error = parse("[0x01").expect_err("unclosed");
        assert_eq!(error.offset, 5);
    }
}
