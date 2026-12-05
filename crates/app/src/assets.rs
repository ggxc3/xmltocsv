//! Ikony: predvolená sada GPUI Kit a niekoľko ďalších z Lucide.

use std::borrow::Cow;

use gpui_kit::{AssetSource, Result, SharedString};

gpui_kit::assets::icon_assets!(ExtraIcons, [FileUp, FileSpreadsheet, Upload, Download, Trash]);

pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match ExtraIcons.load(path)? {
            Some(icon) => Ok(Some(icon)),
            None => gpui_kit::assets::Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut list = ExtraIcons.list(path)?;
        list.extend(gpui_kit::assets::Assets.list(path)?);
        Ok(list)
    }
}
