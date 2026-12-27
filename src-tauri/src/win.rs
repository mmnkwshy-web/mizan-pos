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

    #[repr(C)]
    struct GdiDoc {
        size: i32,
        name: *const u16,
        output: *const u16,
        datatype: *const u16,
        kind: u32,
    }
    /// رأس صورة بلون واحد لكل نقطة، ومعه لونان: أبيض ثم أسود
    #[repr(C)]
    struct MonoBitmap {
        size: u32,
        width: i32,
        height: i32,
        planes: u16,
        bits: u16,
        compression: u32,
        image_size: u32,
        xppm: i32,
        yppm: i32,
        used: u32,
        important: u32,
        colors: [u32; 2],
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn CreateDCW(driver: *const u16, device: *const u16, port: *const u16, mode: *const c_void) -> Handle;
        fn DeleteDC(dc: Handle) -> i32;
        fn GetDeviceCaps(dc: Handle, index: i32) -> i32;
        fn StartDocW(dc: Handle, info: *const GdiDoc) -> i32;
        fn EndDoc(dc: Handle) -> i32;
        fn AbortDoc(dc: Handle) -> i32;
        fn StartPage(dc: Handle) -> i32;
        fn EndPage(dc: Handle) -> i32;
        fn SetStretchBltMode(dc: Handle, mode: i32) -> i32;
        fn StretchDIBits(dc: Handle, x: i32, y: i32, w: i32, h: i32, sx: i32, sy: i32, sw: i32, sh: i32, bits: *const c_void, info: *const MonoBitmap, usage: u32, rop: u32) -> i32;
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

    /// صورة بالأبيض والأسود (بت لكل نقطة، 1 = أسود) بدقة 8 نقاط لكل ملم.
    /// output: ملف بدل الطابعة، للاختبار فقط.
    pub fn print_image(printer: &str, width: usize, data: &[u8], output: Option<&str>) -> Result<(), String> {
        let stride = width / 8;
        if width == 0 || width % 32 != 0 || data.is_empty() || data.len() % stride != 0 {
            return Err("صورة الوصل غير صالحة".into());
        }
        let (driver, name, title) = (wide("WINSPOOL"), wide(printer), wide("Receipt"));
        let file = output.map(wide);
        unsafe {
            let dc = CreateDCW(driver.as_ptr(), name.as_ptr(), null(), null());
            if dc.is_null() {
                return Err(format!("تعذر فتح الطابعة: {printer}"));
            }
            let cap = |i: i32| GetDeviceCaps(dc, i).max(1) as f64;
            let (page_w, page_h, dpi_x, dpi_y) = (cap(8), cap(10), cap(88), cap(90));
            // المقاس الحقيقي، ويصغر إن كانت مساحة الطباعة أضيق
            let fit = (page_w / (width as f64 / 203.0 * dpi_x)).min(1.0);
            let out_w = (width as f64 / 203.0 * dpi_x * fit).round() as i32;
            let row_h = dpi_y / 203.0 * fit;
            let per_page = ((page_h / row_h).floor() as usize).max(1);
            let info = GdiDoc { size: std::mem::size_of::<GdiDoc>() as i32, name: title.as_ptr(), output: file.as_ref().map_or(null(), |f| f.as_ptr()), datatype: null(), kind: 0 };
            let mut ok = StartDocW(dc, &info) > 0;
            if ok {
                for part in data.chunks(per_page * stride) {
                    let n = (part.len() / stride) as i32;
                    // ارتفاع سالب: الصورة من الأعلى إلى الأسفل
                    let head = MonoBitmap { size: 40, width: width as i32, height: -n, planes: 1, bits: 1, compression: 0, image_size: part.len() as u32, xppm: 0, yppm: 0, used: 2, important: 2, colors: [0x00FF_FFFF, 0] };
                    ok = StartPage(dc) > 0;
                    if ok {
                        SetStretchBltMode(dc, 3);
                        let h = (n as f64 * row_h).round().max(1.0) as i32;
                        let drawn = StretchDIBits(dc, 0, 0, out_w, h, 0, 0, width as i32, n, part.as_ptr() as *const c_void, &head, 0, 0x00CC_0020);
                        ok = drawn != 0 && drawn != -1 && EndPage(dc) > 0;
                    }
                    if !ok {
                        break;
                    }
                }
                ok = if ok { EndDoc(dc) > 0 } else { AbortDoc(dc); false };
            }
            DeleteDC(dc);
            if ok {
                Ok(())
            } else {
                Err("فشلت الطباعة. تأكد أن الطابعة موصولة وفيها ورق.".into())
            }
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
    pub fn print_image(_: &str, _: usize, _: &[u8], _: Option<&str>) -> Result<(), String> {
        Err("الطباعة المباشرة متاحة على ويندوز فقط".into())
    }
    pub fn print_raw(_: &str, _: &[u8]) -> Result<(), String> {
        Err("الطباعة المباشرة متاحة على ويندوز فقط".into())
    }
}

pub use imp::*;

#[cfg(all(test, windows))]
mod tests {
    /// يطبع صورة فعلية عبر تعريف طابعة PDF في ويندوز إلى ملف
    #[test]
    fn prints_through_windows_driver() {
        const PDF: &str = "Microsoft Print to PDF";
        let list = super::printers();
        println!("الطابعات: {list:?}");
        assert!(super::print_image("طابعة غير موجودة", 576, &[0; 72], None).is_err());
        if !list.iter().any(|p| p == PDF) {
            println!("SKIPPED: لا توجد طابعة PDF");
            return;
        }
        let path = std::env::current_dir().unwrap().join("print-test.pdf");
        let _ = std::fs::remove_file(&path);
        // مربعات سوداء على 600 سطر
        let data: Vec<u8> = (0..600 * 72).map(|i| if (i / 72 / 40 + i % 72 / 5) % 2 == 0 { 255 } else { 0 }).collect();
        super::print_image(PDF, 576, &data, path.to_str()).unwrap();
        for _ in 0..40 {
            if std::fs::metadata(&path).map(|m| m.len() > 500).unwrap_or(false) {
                println!("PRINTED {} bytes", std::fs::metadata(&path).unwrap().len());
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        panic!("لم يُنشأ ملف الطباعة");
    }
}
