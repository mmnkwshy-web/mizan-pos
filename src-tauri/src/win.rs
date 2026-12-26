//! استدعاءات ويندوز المباشرة: قائمة الطابعات والطباعة الخام ورسالة الخطأ.

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};

    type Handle = *mut c_void;

    #[repr(C)]
    struct DocInfo1 {
        name: *const u16,
        output: *const u16,
        datatype: *const u16,
    }
    #[repr(C)]
    struct PrinterInfo4 {
        name: *const u16,
        server: *const u16,
        attributes: u32,
    }

    #[link(name = "winspool")]
    extern "system" {
        fn OpenPrinterW(name: *const u16, handle: *mut Handle, defaults: *const c_void) -> i32;
        fn ClosePrinter(h: Handle) -> i32;
        fn StartDocPrinterW(h: Handle, level: u32, info: *const DocInfo1) -> u32;
        fn EndDocPrinter(h: Handle) -> i32;
        fn StartPagePrinter(h: Handle) -> i32;
        fn EndPagePrinter(h: Handle) -> i32;
        fn WritePrinter(h: Handle, buf: *const c_void, len: u32, written: *mut u32) -> i32;
        fn EnumPrintersW(flags: u32, name: *const u16, level: u32, buf: *mut u8, size: u32, needed: *mut u32, count: *mut u32) -> i32;
    }
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(h: Handle, text: *const u16, title: *const u16, kind: u32) -> i32;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    pub fn fatal(msg: &str) {
        let (m, t) = (wide(msg), wide("ميزان"));
        // خطأ + كتابة من اليمين لليسار
        unsafe { MessageBoxW(null_mut(), m.as_ptr(), t.as_ptr(), 0x10 | 0x0010_0000 | 0x0008_0000) };
    }

    pub fn printers() -> Vec<String> {
        const LOCAL_AND_CONNECTED: u32 = 2 | 4;
        let (mut needed, mut count) = (0u32, 0u32);
        unsafe {
            EnumPrintersW(LOCAL_AND_CONNECTED, null(), 4, null_mut(), 0, &mut needed, &mut count);
            if needed == 0 {
                return Vec::new();
            }
            // u64 لضمان محاذاة الذاكرة
            let mut buf = vec![0u64; needed as usize / 8 + 1];
            let size = (buf.len() * 8) as u32;
            if EnumPrintersW(LOCAL_AND_CONNECTED, null(), 4, buf.as_mut_ptr() as *mut u8, size, &mut needed, &mut count) == 0 {
                return Vec::new();
            }
            let list = std::slice::from_raw_parts(buf.as_ptr() as *const PrinterInfo4, count as usize);
            list.iter()
                .filter(|p| !p.name.is_null())
                .map(|p| {
                    let mut n = 0;
                    while *p.name.add(n) != 0 {
                        n += 1;
                    }
                    String::from_utf16_lossy(std::slice::from_raw_parts(p.name, n))
                })
                .collect()
        }
    }

    pub fn print_raw(printer: &str, data: &[u8]) -> Result<(), String> {
        let name = wide(printer);
        let (doc, raw) = (wide("Receipt"), wide("RAW"));
        let mut h: Handle = null_mut();
        unsafe {
            if OpenPrinterW(name.as_ptr(), &mut h, null()) == 0 {
                return Err(format!("تعذر فتح الطابعة: {printer}"));
            }
            let info = DocInfo1 { name: doc.as_ptr(), output: null(), datatype: raw.as_ptr() };
            let mut ok = StartDocPrinterW(h, 1, &info) != 0;
            if ok {
                ok = StartPagePrinter(h) != 0;
                let mut at = 0usize;
                while ok && at < data.len() {
                    let part = &data[at..];
                    let mut n = 0u32;
                    ok = WritePrinter(h, part.as_ptr() as *const c_void, part.len() as u32, &mut n) != 0 && n > 0;
                    at += n as usize;
                }
                EndPagePrinter(h);
                EndDocPrinter(h);
            }
            ClosePrinter(h);
            if ok {
                Ok(())
            } else {
                Err("فشلت الطباعة. تأكد أن الطابعة موصولة وفيها ورق.".into())
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn fatal(msg: &str) {
        eprintln!("{msg}");
    }
    pub fn printers() -> Vec<String> {
        Vec::new()
    }
    pub fn print_raw(_: &str, _: &[u8]) -> Result<(), String> {
        Err("الطباعة المباشرة متاحة على ويندوز فقط".into())
    }
}

pub use imp::*;
