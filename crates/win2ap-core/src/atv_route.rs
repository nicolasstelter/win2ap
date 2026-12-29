//! Route Apple TV audio to Bluetooth outputs via MRP before RAOP stream (`atv-mrp-route` feature).

use crate::settings::{AppSettings, AtvHeadphoneRouteSettings};
/// Call before starting outbound audio when [AtvHeadphoneRouteSettings::enabled].
pub fn apply_before_stream(
    settings: &AppSettings,
    targets: &[crate::session::StreamTarget],
    log: &mut dyn FnMut(&str),
) -> anyhow::Result<()> {
    let route = &settings.atv_headphone_route;
    if !route.enabled || route.output_device_uids.is_empty() {
        return Ok(());
    }

    let Some(target) = targets
        .iter()
        .find(|t| route_applies(route, &t.speaker_id, &t.host, t.port))
    else {
        return Ok(());
    };

    log("[health] episode=atv_route_start detail=mrp_set_output");

    #[cfg(feature = "atv-mrp-route")]
    {
        let storage = crate::paths::AppPaths::atv_mrp_storage_file();
        let host = target.host.clone();
        let uids = route.output_device_uids.clone();
        let result = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?
            .block_on(crate::adapters::pyatv_mrp::set_output_devices(
                &host,
                &storage,
                &uids,
            ));
        match result {
            Ok(()) => {
                log(&format!(
                    "[health] episode=atv_route_ok detail=host={host} uids={}",
                    uids.join(",")
                ));
                Ok(())
            }
            Err(e) => {
                log(&format!("[health] episode=atv_route_fail detail={e:#}"));
                if route.strict {
                    Err(e)
                } else {
                    Ok(())
                }
            }
        }
    }

    #[cfg(not(feature = "atv-mrp-route"))]
    {
        log(&format!(
            "[health] episode=atv_route_fail detail=win2ap built without atv-mrp-route feature host={}",
            target.host
        ));
        if route.strict {
            anyhow::bail!("atv-mrp-route feature not enabled in this build");
        }
        Ok(())
    }
}

fn route_applies(route: &AtvHeadphoneRouteSettings, spk_id: &str, _host: &str, _port: u16) -> bool {
    route
        .apple_tv_speaker_id
        .as_deref()
        .is_some_and(|id| id == spk_id)
}