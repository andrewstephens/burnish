use std::io::Write;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

const MESSAGES: &[&str] = &[
    "Tossing tokens into the fire...",
    "Convincing the electrons to cooperate...",
    "Whispering sweet nothings to the neural network...",
    "Consulting the oracle of filenames...",
    "Teaching a robot to read the spines of books...",
    "Blowing dust off the dictionary...",
    "Splitting atoms... er, splitting words...",
    "Herding semicolons into formation...",
    "Bribing the tokenizer with compute...",
    "Untangling the spaghetti of characters...",
    "Summoning the ghost of good naming conventions...",
    "Translating from robot to human...",
    "Judging your file naming conventions...",
    "Feeding filenames into the idea machine...",
    "Rereading the Rust Book...",
];

const SPINNER_FRAMES: &[char] = &['|', '/', '-', '\\'];

pub struct Spinner {
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl Spinner {
    pub fn start() -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let stop_clone = stop.clone();

        let handle = std::thread::spawn(move || {
            let mut rng_state: u32 = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .subsec_nanos();
            if rng_state == 0 {
                rng_state = 1;
            }

            let mut msg_idx = xorshift(&mut rng_state) as usize % MESSAGES.len();
            let mut frame = 0usize;
            let mut ticks = 0u32;

            while !stop_clone.load(Ordering::Relaxed) {
                let spinner = SPINNER_FRAMES[frame % SPINNER_FRAMES.len()];
                let msg = MESSAGES[msg_idx % MESSAGES.len()];

                eprint!("\r\x1b[2K  {spinner} {msg}");
                let _ = std::io::stderr().flush();

                std::thread::sleep(std::time::Duration::from_millis(120));
                frame += 1;
                ticks += 1;

                // Swap message every ~3 seconds (25 ticks * 120ms)
                if ticks.is_multiple_of(25) {
                    msg_idx = xorshift(&mut rng_state) as usize % MESSAGES.len();
                }
            }

            eprint!("\r\x1b[2K");
            let _ = std::io::stderr().flush();
        });

        Self {
            stop,
            handle: Some(handle),
        }
    }

    pub fn stop(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for Spinner {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn xorshift(state: &mut u32) -> u32 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *state = x;
    x
}
