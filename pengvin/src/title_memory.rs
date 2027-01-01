use pengvin_kit::pengvin_mod::hooks::Memory;

pub(crate) fn read_text(memory: Memory, ptr: usize, bytes: &mut [u8]) -> Option<&str> {
    let mut n = 0;
    while n < bytes.len() {
        // A short terminated string need not have a readable page after it.
        let address = ptr + n;
        let size = (bytes.len() - n).min(4096 - (address & 4095));
        if !memory.read(address, &mut bytes[n..n + size]) {
            return None;
        }
        if let Some(zero) = bytes[n..n + size].iter().position(|&b| b == 0) {
            let text = std::str::from_utf8(&bytes[..n + zero]).ok()?.trim();
            return (!text.is_empty() && !text.chars().any(char::is_control)).then_some(text);
        }
        n += size;
    }
    None
}
