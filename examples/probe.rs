fn main() -> Result<(), String> {
    sdl2::hint::set("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "1");
    let s = sdl2::init()?;
    let j = s.joystick()?;
    let mut p = s.event_pump()?;
    let mut devices = vec![];
    for i in 0..j.num_joysticks()? {
        let d = j.open(i).map_err(|e| e.to_string())?;
        println!(
            "{} {} axes={} buttons={}",
            d.name(),
            d.guid(),
            d.num_axes(),
            d.num_buttons()
        );
        devices.push(d);
    }
    let mut last = String::new();
    for _ in 0..150 {
        p.pump_events();
        j.update();
        let line = devices
            .iter()
            .map(|d| {
                format!(
                    "{:?}",
                    (0..d.num_axes())
                        .map(|a| d.axis(a).ok())
                        .collect::<Vec<_>>()
                )
            })
            .collect::<String>();
        if line != last {
            println!("{line}");
            last = line;
        }
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    Ok(())
}
