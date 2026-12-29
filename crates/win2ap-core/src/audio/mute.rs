/// Best-effort mute flag — full endpoint mute is optional on this platform.
pub struct LocalMute;

impl LocalMute {
    pub fn try_mute_default() -> anyhow::Result<Self> {
        Ok(Self)
    }

    pub fn restore(&self) -> anyhow::Result<()> {
        Ok(())
    }
}
