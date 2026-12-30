#![allow(dead_code)]
mod sim {
    #[derive(Debug, Default, Clone, Copy)]
    pub struct Input {
        pub steer: f32,
        pub gas: f32,
        pub brake: f32,
        pub clutch: f32,
        pub hand: bool,
        pub keys: bool,
    }
}
#[path = "../src/wheel.rs"]
mod wheel;
fn main() {
    let mut w = wheel::Wheel::start();
    let mut lo = [1f32; 4];
    let mut hi = [0f32; 4];
    let mut last = [99f32; 4];
    let start = std::time::Instant::now();
    let mut prev = 0;
    while start.elapsed().as_secs() < 100 {
        let input = w.poll();
        if let Some(r) = w.live {
            for i in 0..4 {
                lo[i] = lo[i].min(r.axes[i]);
                hi[i] = hi[i].max(r.axes[i]);
            }
            if prev != start.elapsed().as_secs() && r.axes != last {
                println!(
                    "{prev}s raw {:?} decoded {:.3}/{:.3}/{:.3} bounds {:?} {:?}",
                    r.axes, input.steer, input.gas, input.brake, lo, hi
                );
                last = r.axes;
                prev = start.elapsed().as_secs()
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(6));
    }
    println!("Range {:?} to {:?}", lo, hi);
}
