// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Test plugin whose `span-load` never returns, or, for a negative span,
//! sleeps that many seconds first. Used to prove the host's time limit
//! interrupts endless loops and ends waiting (`ohl-plugins` tests).

wit_bindgen::generate!({
    world: "plugin",
    path: "../../../crates/ohl-plugins/wit",
});

struct Runaway;

impl Guest for Runaway {
    fn describe() -> PluginInfo {
        PluginInfo {
            name: "runaway".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            description: "Never returns from span-load".into(),
        }
    }

    fn span_load(load_per_meter: f64, span_length: f64) -> f64 {
        if span_length < 0.0 {
            std::thread::sleep(std::time::Duration::from_secs_f64(-span_length));
            return load_per_meter;
        }
        let mut x = load_per_meter;
        loop {
            x = core::hint::black_box(x + 1.0);
        }
    }
}

export!(Runaway);
