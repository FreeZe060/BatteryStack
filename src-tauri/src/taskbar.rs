//! Ce qu'il faut savoir de la barre des tâches pour dessiner les icônes :
//! sa couleur (thème clair ou sombre) et la taille des icônes du tray,
//! qui dépend de la mise à l'échelle de l'écran (100 %, 125 %, 150 %…).
//!
//! Les deux sont relus à chaque lecture des batteries : si tu changes de
//! thème ou d'échelle, les icônes suivent à la lecture suivante.

use crate::icon::Style;

/// Style actuel de la barre des tâches. Hors Windows : valeurs par défaut.
pub fn current_style() -> Style {
    #[cfg(windows)]
    {
        Style {
            size: windows_impl::tray_icon_size(),
            light_taskbar: windows_impl::light_taskbar(),
        }
    }
    #[cfg(not(windows))]
    {
        Style::default()
    }
}

#[cfg(windows)]
mod windows_impl {
    use crate::icon::DEFAULT_SIZE;
    use windows::core::w;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
    use windows::Win32::UI::HiDpi::{GetDpiForSystem, GetDpiForWindow, GetSystemMetricsForDpi};
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, SM_CXSMICON};

    /// Taille en pixels des icônes du tray : la « petite icône » de Windows
    /// pour le DPI de l'écran de la barre des tâches.
    pub fn tray_icon_size() -> u32 {
        // `unsafe` : ce sont des fonctions de l'API Windows (du C), que Rust
        // ne peut pas vérifier. Elles ne prennent que des valeurs simples ici.
        let size = unsafe {
            // « Shell_TrayWnd » est la fenêtre de la barre des tâches principale.
            let dpi = match FindWindowW(w!("Shell_TrayWnd"), None) {
                Ok(taskbar) => GetDpiForWindow(taskbar),
                Err(_) => 0,
            };
            let dpi = if dpi == 0 { GetDpiForSystem() } else { dpi };
            GetSystemMetricsForDpi(SM_CXSMICON, dpi)
        };
        // On reste dans des valeurs raisonnables si Windows renvoie n'importe quoi.
        if (DEFAULT_SIZE as i32..=128).contains(&size) {
            size as u32
        } else {
            DEFAULT_SIZE
        }
    }

    /// `true` si la barre des tâches est claire (Paramètres > Personnalisation
    /// > Couleurs > « Choisir votre mode Windows » sur Clair).
    pub fn light_taskbar() -> bool {
        let mut value: u32 = 0;
        let mut len = std::mem::size_of::<u32>() as u32;
        // SAFETY : on passe l'adresse d'un u32 et sa taille ; Windows
        // n'écrit pas au-delà de `len` octets.
        let result = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
                w!("SystemUsesLightTheme"),
                RRF_RT_REG_DWORD,
                None,
                Some(&mut value as *mut u32 as *mut _),
                Some(&mut len),
            )
        };
        // Valeur absente (vieux Windows 10) : barre sombre, le défaut.
        result.is_ok() && value == 1
    }
}
