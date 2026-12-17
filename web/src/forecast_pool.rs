//! JavaScript bindings for the GR2 planner's shared-memory forecast workers.
//! The pool itself belongs to the planner; this page supplies its wake hook.
use reverserally_game::physics::gr2_ai::forecast_workers;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = globalThis, js_name = wakeForecastWorkers)]
    fn wake_workers();
}

#[wasm_bindgen]
pub fn enable_forecast_workers(enabled: bool) {
    if enabled {
        forecast_workers::enable(|| wake_workers());
    } else {
        forecast_workers::disable();
    }
}

/// Called by a worker whose module trapped, possibly mid-forecast.
#[wasm_bindgen]
pub fn forecast_worker_stopped() {
    forecast_workers::stopped();
}

#[wasm_bindgen]
pub fn forecast_results_used() -> u32 {
    forecast_workers::results_used()
}

#[wasm_bindgen]
pub fn forecast_module() -> JsValue {
    wasm_bindgen::module()
}

#[wasm_bindgen]
pub fn work_on_forecast() {
    forecast_workers::work();
}
