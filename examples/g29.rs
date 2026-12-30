fn main() {
    let api = hidapi::HidApi::new().unwrap();
    for info in api
        .device_list()
        .filter(|i| i.vendor_id() == 0x46d && i.product_id() == 0xc24f && i.usage_page() == 1)
    {
        println!(
            "G29 shared: {} usage {}",
            !api.get_open_exclusive(),
            info.usage()
        );
        let d = info.open_device(&api).unwrap();
        let mut data = [0; 64];
        for _ in 0..4 {
            let n = d.read_timeout(&mut data, 400).unwrap();
            println!("{n} {:?}", &data[..n.min(12)]);
        }
        data[0] = 0;
        println!(
            "status {:?} {:?}",
            d.get_input_report(&mut data),
            &data[..12]
        );
    }
}
