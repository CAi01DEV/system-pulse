use amd_adlx::*;
use std::ffi::CStr;
use std::ptr::null_mut;

fn main() {
    let helper = match AdlxHelper::new() {
        Ok(h) => h,
        Err(e) => {
            println!("STATUS\tADLX unavailable: {:?}", e);
            return;
        }
    };

    unsafe {
        let sys = helper.system_services();
        let sv = &*(*sys).pVtbl;

        let mut perf: *mut IADLXPerformanceMonitoringServices =
            null_mut();

        if !adlx_succeeded(
            (sv.GetPerformanceMonitoringServices)(sys, &mut perf)
        ) || perf.is_null() {
            return;
        }

        let pv = &*(*perf).pVtbl;
        let mut list: *mut IADLXGPUList = null_mut();

        if adlx_succeeded((sv.GetGPUs)(sys, &mut list))
            && !list.is_null()
        {
            let lv = &*(*list).pVtbl;

            for idx in (lv.Begin)(list)..(lv.End)(list) {
                let mut gpu: *mut IADLXGPU = null_mut();

                if !adlx_succeeded(
                    (lv.At_GPUList)(list, idx, &mut gpu)
                ) || gpu.is_null() {
                    continue;
                }

                let gv = &*(*gpu).pVtbl;
                let mut name_ptr = std::ptr::null();

                let name = if adlx_succeeded(
                    (gv.Name)(gpu, &mut name_ptr)
                ) && !name_ptr.is_null() {
                    CStr::from_ptr(name_ptr)
                        .to_string_lossy()
                        .replace('\t', " ")
                        .replace('\n', " ")
                } else {
                    format!("AMD adapter {}", idx)
                };

                let mut temperature = String::new();
                let mut rpm = String::new();

                let mut support: *mut IADLXGPUMetricsSupport =
                    null_mut();

                if adlx_succeeded(
                    (pv.GetSupportedGPUMetrics)(
                        perf, gpu, &mut support
                    )
                ) && !support.is_null()
                {
                    let sp = &*(*support).pVtbl;
                    let mut metrics: *mut IADLXGPUMetrics =
                        null_mut();

                    if adlx_succeeded(
                        (pv.GetCurrentGPUMetrics)(
                            perf, gpu, &mut metrics
                        )
                    ) && !metrics.is_null()
                    {
                        let mv = &*(*metrics).pVtbl;
                        let mut supported: adlx_bool = 0;
                        let mut t: adlx_double = 0.0;

                        if adlx_succeeded(
                            (sp.IsSupportedGPUTemperature)(
                                support, &mut supported
                            )
                        ) && supported != 0
                            && adlx_succeeded(
                                (mv.GPUTemperature)(metrics, &mut t)
                            )
                            && t.is_finite()
                            && t > 0.0 && t <= 150.0
                        {
                            temperature = t.to_string();
                        }

                        supported = 0;
                        let mut fan: adlx_int = 0;

                        if adlx_succeeded(
                            (sp.IsSupportedGPUFanSpeed)(
                                support, &mut supported
                            )
                        ) && supported != 0
                            && adlx_succeeded(
                                (mv.GPUFanSpeed)(metrics, &mut fan)
                            )
                            && (0..=20000).contains(&fan)
                        {
                            rpm = fan.to_string();
                        }

                        (mv.Release)(metrics);
                    }

                    (sp.Release)(support);
                }

                println!(
                    "GPU\t{}\t{}\t{}",
                    name, temperature, rpm
                );

                (gv.Release)(gpu);
            }

            (lv.Release)(list);
        }

        (pv.Release)(perf);
    }
}
