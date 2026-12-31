//! ImageIO encoding for the USB stream, with borrowed RGB pixel data.
use std::{
    ffi::{c_char, c_void},
    ptr, slice,
};
type Cf = *const c_void;

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(object: Cf);
    fn CFDataCreateMutable(allocator: Cf, capacity: isize) -> Cf;
    fn CFDataGetLength(data: Cf) -> isize;
    fn CFDataGetBytePtr(data: Cf) -> *const u8;
    fn CFStringCreateWithCString(allocator: Cf, text: *const c_char, encoding: u32) -> Cf;
    fn CFNumberCreate(allocator: Cf, kind: isize, value: Cf) -> Cf;
    fn CFDictionaryCreate(
        allocator: Cf,
        keys: *const Cf,
        values: *const Cf,
        count: isize,
        key_callbacks: Cf,
        value_callbacks: Cf,
    ) -> Cf;
}
#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGColorSpaceCreateDeviceRGB() -> Cf;
    fn CGDataProviderCreateWithData(
        context: *mut c_void,
        data: Cf,
        size: usize,
        release: extern "C" fn(*mut c_void, Cf, usize),
    ) -> Cf;
    fn CGImageCreate(
        width: usize,
        height: usize,
        bits_per_component: usize,
        bits_per_pixel: usize,
        bytes_per_row: usize,
        color_space: Cf,
        bitmap_info: u32,
        provider: Cf,
        decode: *const f64,
        interpolate: bool,
        intent: i32,
    ) -> Cf;
}
#[link(name = "ImageIO", kind = "framework")]
unsafe extern "C" {
    static kCGImageDestinationLossyCompressionQuality: Cf;
    fn CGImageDestinationCreateWithData(data: Cf, kind: Cf, count: usize, options: Cf) -> Cf;
    fn CGImageDestinationAddImage(destination: Cf, image: Cf, options: Cf);
    fn CGImageDestinationFinalize(destination: Cf) -> bool;
}

struct Owned(Cf);
impl Owned {
    fn new(object: Cf) -> Option<Self> {
        (!object.is_null()).then(|| Self(object))
    }
}
impl Drop for Owned {
    fn drop(&mut self) {
        unsafe { CFRelease(self.0) }
    }
}
extern "C" fn keep_borrowed(_: *mut c_void, _: Cf, _: usize) {}

pub fn encode(rgba: &[u8], width: usize, height: usize) -> Option<Vec<u8>> {
    let stride = width.checked_mul(4)?;
    if rgba.len() != stride.checked_mul(height)? {
        return None;
    }
    let nil = ptr::null();
    // The provider borrows `rgba`. The destination, image and provider are
    // released in that order before the slice can be reused by the caller.
    unsafe {
        let provider = Owned::new(CGDataProviderCreateWithData(
            ptr::null_mut(),
            rgba.as_ptr().cast(),
            rgba.len(),
            keep_borrowed,
        ))?;
        let space = Owned::new(CGColorSpaceCreateDeviceRGB())?;
        let image = Owned::new(CGImageCreate(
            width,
            height,
            8,
            32,
            stride,
            space.0,
            5, // kCGImageAlphaNoneSkipLast
            provider.0,
            ptr::null(),
            false,
            0,
        ))?;
        let data = Owned::new(CFDataCreateMutable(nil, 0))?;
        let format = Owned::new(CFStringCreateWithCString(
            nil,
            c"public.jpeg".as_ptr(),
            0x08000100,
        ))?;
        let quality = 0.77f32;
        let quality = Owned::new(CFNumberCreate(nil, 5, (&quality as *const f32).cast()))?;
        let key = kCGImageDestinationLossyCompressionQuality;
        let options = Owned::new(CFDictionaryCreate(nil, &key, &quality.0, 1, nil, nil))?;
        let destination = Owned::new(CGImageDestinationCreateWithData(data.0, format.0, 1, nil))?;
        CGImageDestinationAddImage(destination.0, image.0, options.0);
        if !CGImageDestinationFinalize(destination.0) {
            return None;
        }
        let length = usize::try_from(CFDataGetLength(data.0)).ok()?;
        let bytes = CFDataGetBytePtr(data.0);
        if length == 0 || bytes.is_null() {
            return None;
        }
        Some(slice::from_raw_parts(bytes, length).to_vec())
    }
}

#[test]
fn native_jpeg_keeps_dimensions_and_rgb_order() {
    let rgb = [220, 38, 15, 240].repeat(48 * 24);
    let jpeg = encode(&rgb, 48, 24).unwrap();
    let image = image::load_from_memory(&jpeg).unwrap().to_rgb8();
    assert_eq!(image.dimensions(), (48, 24));
    let [r, g, b] = image.get_pixel(10, 10).0;
    assert!(r > 200 && g < 60 && b < 32);
}
