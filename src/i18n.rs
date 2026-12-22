use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Lang {
    #[default]
    Ru,
    En,
    Uk,
}

impl Lang {
    pub fn label(self) -> &'static str {
        match self {
            Lang::Ru => "Русский",
            Lang::En => "English",
            Lang::Uk => "Українська",
        }
    }
}

pub fn tr(lang: Lang, key: &str) -> &'static str {
    match (lang, key) {
        // Tabs
        (Lang::Ru, "tab_now") => "Сейчас",
        (Lang::En, "tab_now") => "Now",
        (Lang::Uk, "tab_now") => "Зараз",

        (Lang::Ru, "tab_search") => "Поиск",
        (Lang::En, "tab_search") => "Search",
        (Lang::Uk, "tab_search") => "Пошук",

        (Lang::Ru, "tab_system") => "Система",
        (Lang::En, "tab_system") => "System",
        (Lang::Uk, "tab_system") => "Система",

        (Lang::Ru, "tab_time") => "Время",
        (Lang::En, "tab_time") => "Time",
        (Lang::Uk, "tab_time") => "Час",

        (Lang::Ru, "tab_clip") => "Буфер",
        (Lang::En, "tab_clip") => "Clipboard",
        (Lang::Uk, "tab_clip") => "Буфер",

        (Lang::Ru, "tab_settings") => "Настройки",
        (Lang::En, "tab_settings") => "Settings",
        (Lang::Uk, "tab_settings") => "Налаштування",

        // Search
        (Lang::Ru, "search_placeholder") => "Поиск программ, файлов, калькулятор, >команды...",
        (Lang::En, "search_placeholder") => "Search apps, files, math, or >commands...",
        (Lang::Uk, "search_placeholder") => "Пошук програм, файлів, калькулятор, >команди...",

        (Lang::Ru, "indexing") => "Индексация...",
        (Lang::En, "indexing") => "Indexing...",
        (Lang::Uk, "indexing") => "Індексація...",

        (Lang::Ru, "items_suffix") => "эл.",
        (Lang::En, "items_suffix") => "items",
        (Lang::Uk, "items_suffix") => "ел.",

        (Lang::Ru, "calc_copy_hint") => "Клик или Enter: копировать",
        (Lang::En, "calc_copy_hint") => "Click or Enter to copy",
        (Lang::Uk, "calc_copy_hint") => "Клік або Enter: копіювати",

        (Lang::Ru, "search_empty_indexing") => "Индексирую приложения и папки пользователя...",
        (Lang::En, "search_empty_indexing") => "Indexing applications and user folders...",
        (Lang::Uk, "search_empty_indexing") => "Індексую програми та папки користувача...",

        (Lang::Ru, "search_empty_none") => "Ничего не найдено. Попробуйте >timer или >clip",
        (Lang::En, "search_empty_none") => "No matches found. Try >timer or >clip",
        (Lang::Uk, "search_empty_none") => "Нічого не знайдено. Спробуйте >timer або >clip",

        (Lang::Ru, "hint_open_folder") => "Enter Открыть · Ctrl+Enter Папка",
        (Lang::En, "hint_open_folder") => "Enter Open · Ctrl+Enter Folder",
        (Lang::Uk, "hint_open_folder") => "Enter Відкрити · Ctrl+Enter Тека",

        (Lang::Ru, "hint_run") => "Enter Запустить",
        (Lang::En, "hint_run") => "Enter Run",
        (Lang::Uk, "hint_run") => "Enter Запустити",

        (Lang::Ru, "search_footer") => "Alt+Space Поиск · > Команды · Перетаскивание за шапку · Esc Скрыть",
        (Lang::En, "search_footer") => "Alt+Space Search · > Commands · Drag header · Esc Close",
        (Lang::Uk, "search_footer") => "Alt+Space Пошук · > Команди · Перетягування за шапку · Esc Сховати",

        // Quick commands
        (Lang::Ru, "cmd_timer") => "Запустить таймер фокуса (например >timer 10m)",
        (Lang::En, "cmd_timer") => "Start focus timer (or >timer 10m)",
        (Lang::Uk, "cmd_timer") => "Запустити таймер фокусу (напр. >timer 10m)",

        (Lang::Ru, "cmd_clip") => "Открыть историю буфера обмена",
        (Lang::En, "cmd_clip") => "Open clipboard history",
        (Lang::Uk, "cmd_clip") => "Відкрити історію буфера обміну",

        (Lang::Ru, "cmd_center") => "Вернуть островок в центр экрана",
        (Lang::En, "cmd_center") => "Center island on screen",
        (Lang::Uk, "cmd_center") => "Повернути острівець у центр екрана",

        (Lang::Ru, "cmd_autostart") => "Переключить автозапуск Windows",
        (Lang::En, "cmd_autostart") => "Toggle Windows autostart",
        (Lang::Uk, "cmd_autostart") => "Перемкнути автозапуск Windows",

        (Lang::Ru, "cmd_reindex") => "Переиндексировать локальные файлы",
        (Lang::En, "cmd_reindex") => "Rebuild file search index",
        (Lang::Uk, "cmd_reindex") => "Переіндексувати локальні файли",

        (Lang::Ru, "cmd_lock") => "Заблокировать компьютер",
        (Lang::En, "cmd_lock") => "Lock Windows workstation",
        (Lang::Uk, "cmd_lock") => "Заблокувати комп'ютер",

        (Lang::Ru, "cmd_sleep") => "Перевести ПК в спящий режим",
        (Lang::En, "cmd_sleep") => "Put PC to sleep",
        (Lang::Uk, "cmd_sleep") => "Перевести ПК у режим сну",

        (Lang::Ru, "cmd_exit") => "Закрыть GlassIsland",
        (Lang::En, "cmd_exit") => "Quit GlassIsland",
        (Lang::Uk, "cmd_exit") => "Закрити GlassIsland",

        // Now tab
        (Lang::Ru, "media_none") => "Нет активного воспроизведения",
        (Lang::En, "media_none") => "No active media session",
        (Lang::Uk, "media_none") => "Немає активного відтворення",

        (Lang::Ru, "media_playing") => "Воспроизведение",
        (Lang::En, "media_playing") => "Media playing",
        (Lang::Uk, "media_playing") => "Відтворення",

        (Lang::Ru, "muted") => "Без звука",
        (Lang::En, "muted") => "Muted",
        (Lang::Uk, "muted") => "Без звуку",

        (Lang::Ru, "desktop_ac") => "Сеть AC",
        (Lang::En, "desktop_ac") => "Desktop AC",
        (Lang::Uk, "desktop_ac") => "Мережа AC",

        (Lang::Ru, "bat") => "БАТ",
        (Lang::En, "bat") => "BAT",
        (Lang::Uk, "bat") => "БАТ",

        // System tab
        (Lang::Ru, "sys_threads") => "потоков",
        (Lang::En, "sys_threads") => "threads",
        (Lang::Uk, "sys_threads") => "потоків",

        (Lang::Ru, "sys_no_gpu") => "Физические GPU не обнаружены",
        (Lang::En, "sys_no_gpu") => "No physical GPUs detected",
        (Lang::Uk, "sys_no_gpu") => "Фізичні GPU не знайдено",

        (Lang::Ru, "sys_vram") => "Видеопамять",
        (Lang::En, "sys_vram") => "VRAM",
        (Lang::Uk, "sys_vram") => "Відеопам'ять",

        // Clipboard tab
        (Lang::Ru, "clip_empty") => "История буфера пуста. Скопируйте текст в любом окне.",
        (Lang::En, "clip_empty") => "Clipboard history is empty. Copy text anywhere to save it here.",
        (Lang::Uk, "clip_empty") => "Історія буфера порожня. Скопіюйте текст у будь-якому вікні.",

        (Lang::Ru, "copy") => "Копир.",
        (Lang::En, "copy") => "Copy",
        (Lang::Uk, "copy") => "Копіюв.",

        // Time tab
        (Lang::Ru, "time_timer") => "Таймер",
        (Lang::En, "time_timer") => "Timer",
        (Lang::Uk, "time_timer") => "Таймер",

        (Lang::Ru, "time_stopwatch") => "Секундомер",
        (Lang::En, "time_stopwatch") => "Stopwatch",
        (Lang::Uk, "time_stopwatch") => "Секундомір",

        (Lang::Ru, "time_zones") => "Часовые пояса",
        (Lang::En, "time_zones") => "World Clock",
        (Lang::Uk, "time_zones") => "Часові пояси",

        (Lang::Ru, "start") => "Старт",
        (Lang::En, "start") => "Start",
        (Lang::Uk, "start") => "Старт",

        (Lang::Ru, "pause") => "Пауза",
        (Lang::En, "pause") => "Pause",
        (Lang::Uk, "pause") => "Пауза",

        (Lang::Ru, "resume") => "Дальше",
        (Lang::En, "resume") => "Resume",
        (Lang::Uk, "resume") => "Далі",

        (Lang::Ru, "reset") => "Сброс",
        (Lang::En, "reset") => "Reset",
        (Lang::Uk, "reset") => "Скинути",

        (Lang::Ru, "lap") => "Круг",
        (Lang::En, "lap") => "Lap",
        (Lang::Uk, "lap") => "Коло",

        (Lang::Ru, "local_time") => "Местное время",
        (Lang::En, "local_time") => "Local Time",
        (Lang::Uk, "local_time") => "Місцевий час",

        (Lang::Ru, "add_zone") => "Добавить пояс:",
        (Lang::En, "add_zone") => "Add timezone:",
        (Lang::Uk, "add_zone") => "Додати пояс:",

        // Settings tab
        (Lang::Ru, "set_lang") => "Язык",
        (Lang::En, "set_lang") => "Language",
        (Lang::Uk, "set_lang") => "Мова",

        (Lang::Ru, "set_theme") => "Тема",
        (Lang::En, "set_theme") => "Theme",
        (Lang::Uk, "set_theme") => "Тема",

        (Lang::Ru, "set_style") => "Дизайн",
        (Lang::En, "set_style") => "Design",
        (Lang::Uk, "set_style") => "Дизайн",

        (Lang::Ru, "style_liquid") => "Liquid Glass",
        (Lang::En, "style_liquid") => "Liquid Glass",
        (Lang::Uk, "style_liquid") => "Liquid Glass",

        (Lang::Ru, "style_material") => "Material",
        (Lang::En, "style_material") => "Material",
        (Lang::Uk, "style_material") => "Material",

        (Lang::Ru, "style_spatial") => "Spatial UI",
        (Lang::En, "style_spatial") => "Spatial UI",
        (Lang::Uk, "style_spatial") => "Spatial UI",

        (Lang::Ru, "set_autostart") => "Автозапуск",
        (Lang::En, "set_autostart") => "Autostart",
        (Lang::Uk, "set_autostart") => "Автозапуск",

        (Lang::Ru, "set_dodge") => "Уклонение бок. кнопкой",
        (Lang::En, "set_dodge") => "Side-button dodge",
        (Lang::Uk, "set_dodge") => "Ухилення біч. кнопкою",

        (Lang::Ru, "set_autoupdate") => "Авто-обновление",
        (Lang::En, "set_autoupdate") => "Auto-update",
        (Lang::Uk, "set_autoupdate") => "Авто-оновлення",

        (Lang::Ru, "check_updates") => "Проверить сейчас",
        (Lang::En, "check_updates") => "Check now",
        (Lang::Uk, "check_updates") => "Перевірити зараз",

        (Lang::Ru, "center_btn") => "В центр",
        (Lang::En, "center_btn") => "Center",
        (Lang::Uk, "center_btn") => "У центр",

        (Lang::Ru, "set_support") => "Поддержка",
        (Lang::En, "set_support") => "Support",
        (Lang::Uk, "set_support") => "Підтримка",

        (Lang::Ru, "copy_card") => "Карта · Копир.",
        (Lang::En, "copy_card") => "Card · Copy",
        (Lang::Uk, "copy_card") => "Картка · Копіюв.",

        (Lang::Ru, "toast_card_copied") => "Номер карты скопирован",
        (Lang::En, "toast_card_copied") => "Card number copied",
        (Lang::Uk, "toast_card_copied") => "Номер картки скопійовано",

        (Lang::Ru, "alert_active") => "Тревога",
        (Lang::En, "alert_active") => "Alert",
        (Lang::Uk, "alert_active") => "Тривога",

        (Lang::Ru, "alert_clear") => "Тихо",
        (Lang::En, "alert_clear") => "Clear",
        (Lang::Uk, "alert_clear") => "Тихо",

        (Lang::Ru, "alert_loading") => "...",
        (Lang::En, "alert_loading") => "...",
        (Lang::Uk, "alert_loading") => "...",

        (Lang::Ru, "alert_error") => "Офлайн",
        (Lang::En, "alert_error") => "Offline",
        (Lang::Uk, "alert_error") => "Офлайн",

        (Lang::Ru, "set_alert_city") => "Тревога",
        (Lang::En, "set_alert_city") => "Air alert",
        (Lang::Uk, "set_alert_city") => "Тривога",

        (Lang::Ru, "alert_change") => "Выбрать",
        (Lang::En, "alert_change") => "Change",
        (Lang::Uk, "alert_change") => "Змінити",

        (Lang::Ru, "alert_search_placeholder") => "Введите район или область (напр. пав)...",
        (Lang::En, "alert_search_placeholder") => "Type raion or oblast...",
        (Lang::Uk, "alert_search_placeholder") => "Введіть район або область (напр. пав)...",

        (Lang::Ru, "alert_search_hint") => "↑↓ Выбор  ·  Enter Выбрать  ·  Esc Закрыть",
        (Lang::En, "alert_search_hint") => "Up/Down Select  ·  Enter Pick  ·  Esc Close",
        (Lang::Uk, "alert_search_hint") => "↑↓ Вибір  ·  Enter Обрати  ·  Esc Закрити",

        (Lang::Ru, "alert_no_match") => "Район не найден",
        (Lang::En, "alert_no_match") => "No matching district",
        (Lang::Uk, "alert_no_match") => "Район не знайдено",

        (Lang::Ru, "alert_type_oblast") => "Область",
        (Lang::En, "alert_type_oblast") => "Oblast",
        (Lang::Uk, "alert_type_oblast") => "Область",

        (Lang::Ru, "alert_history_btn") => "История",
        (Lang::En, "alert_history_btn") => "History",
        (Lang::Uk, "alert_history_btn") => "Історія",

        (Lang::Ru, "alert_history_title") => "История за сегодня",
        (Lang::En, "alert_history_title") => "Today's history",
        (Lang::Uk, "alert_history_title") => "Історія за сьогодні",

        (Lang::Ru, "alert_history_empty") => "Сегодня тревог не было",
        (Lang::En, "alert_history_empty") => "No alerts today",
        (Lang::Uk, "alert_history_empty") => "Сьогодні тривог не було",

        (Lang::Ru, "alert_now") => "сейчас",
        (Lang::En, "alert_now") => "now",
        (Lang::Uk, "alert_now") => "зараз",

        (Lang::Ru, "alert_history_hint") => "Esc Закрыть",
        (Lang::En, "alert_history_hint") => "Esc Close",
        (Lang::Uk, "alert_history_hint") => "Esc Закрити",

        (Lang::Ru, "unit_min") => "мин",
        (Lang::En, "unit_min") => "min",
        (Lang::Uk, "unit_min") => "хв",

        (Lang::Ru, "unit_hr") => "ч",
        (Lang::En, "unit_hr") => "h",
        (Lang::Uk, "unit_hr") => "г",

        (Lang::Ru, "alert_banner_on") => "Воздушная тревога!",
        (Lang::En, "alert_banner_on") => "Air raid alert!",
        (Lang::Uk, "alert_banner_on") => "Повітряна тривога!",

        (Lang::Ru, "alert_banner_off") => "Отбой тревоги",
        (Lang::En, "alert_banner_off") => "All clear",
        (Lang::Uk, "alert_banner_off") => "Відбій тривоги",

        (Lang::Ru, "on") => "Вкл",
        (Lang::En, "on") => "On",
        (Lang::Uk, "on") => "Увімк",

        (Lang::Ru, "off") => "Выкл",
        (Lang::En, "off") => "Off",
        (Lang::Uk, "off") => "Вимк",

        (Lang::Ru, "upd_idle") => "Версия",
        (Lang::En, "upd_idle") => "Version",
        (Lang::Uk, "upd_idle") => "Версія",

        (Lang::Ru, "upd_checking") => "Проверка обновлений...",
        (Lang::En, "upd_checking") => "Checking for updates...",
        (Lang::Uk, "upd_checking") => "Перевірка оновлень...",

        (Lang::Ru, "upd_uptodate") => "Установлена актуальная версия",
        (Lang::En, "upd_uptodate") => "Up to date",
        (Lang::Uk, "upd_uptodate") => "Встановлено актуальну версію",

        (Lang::Ru, "upd_nourl") => "URL манифеста не задан (config.json)",
        (Lang::En, "upd_nourl") => "No manifest URL set (config.json)",
        (Lang::Uk, "upd_nourl") => "URL маніфесту не задано (config.json)",

        // Themes
        (Lang::Ru, "theme_obsidian") => "Обсидиан",
        (Lang::En, "theme_obsidian") => "Obsidian",
        (Lang::Uk, "theme_obsidian") => "Обсидіан",

        (Lang::Ru, "theme_frost") => "Лёд",
        (Lang::En, "theme_frost") => "Frost",
        (Lang::Uk, "theme_frost") => "Лід",

        (Lang::Ru, "theme_graphite") => "Графит",
        (Lang::En, "theme_graphite") => "Graphite",
        (Lang::Uk, "theme_graphite") => "Графіт",

        (Lang::Ru, "theme_emerald") => "Изумруд",
        (Lang::En, "theme_emerald") => "Emerald",
        (Lang::Uk, "theme_emerald") => "Смарагд",

        // Tray & toasts
        (Lang::Ru, "tray_search") => "Поиск (Alt+Space)",
        (Lang::En, "tray_search") => "Search (Alt+Space)",
        (Lang::Uk, "tray_search") => "Пошук (Alt+Space)",

        (Lang::Ru, "tray_center") => "Центрировать островок",
        (Lang::En, "tray_center") => "Center Island",
        (Lang::Uk, "tray_center") => "Центрувати острівець",

        (Lang::Ru, "tray_hide") => "Скрыть островок",
        (Lang::En, "tray_hide") => "Hide Island",
        (Lang::Uk, "tray_hide") => "Сховати острівець",

        (Lang::Ru, "tray_show") => "Показать островок",
        (Lang::En, "tray_show") => "Show Island",
        (Lang::Uk, "tray_show") => "Показати острівець",

        (Lang::Ru, "tray_autostart") => "Автозапуск с Windows",
        (Lang::En, "tray_autostart") => "Start with Windows",
        (Lang::Uk, "tray_autostart") => "Автозапуск з Windows",

        (Lang::Ru, "tray_reindex") => "Переиндексировать файлы",
        (Lang::En, "tray_reindex") => "Reindex Files",
        (Lang::Uk, "tray_reindex") => "Переіндексувати файли",

        (Lang::Ru, "tray_quit") => "Выход",
        (Lang::En, "tray_quit") => "Quit GlassIsland",
        (Lang::Uk, "tray_quit") => "Вихід",

        (Lang::Ru, "toast_copied") => "Скопировано",
        (Lang::En, "toast_copied") => "Copied",
        (Lang::Uk, "toast_copied") => "Скопійовано",

        (Lang::Ru, "toast_autostart_on") => "Автозапуск включён",
        (Lang::En, "toast_autostart_on") => "Autostart enabled",
        (Lang::Uk, "toast_autostart_on") => "Автозапуск увімкнено",

        (Lang::Ru, "toast_autostart_off") => "Автозапуск выключен",
        (Lang::En, "toast_autostart_off") => "Autostart disabled",
        (Lang::Uk, "toast_autostart_off") => "Автозапуск вимкнено",

        (Lang::Ru, "toast_reindex") => "Переиндексация файлов...",
        (Lang::En, "toast_reindex") => "Reindexing files...",
        (Lang::Uk, "toast_reindex") => "Переіндексація файлів...",

        (Lang::Ru, "clip_search_placeholder") => "Фильтр буфера...",
        (Lang::En, "clip_search_placeholder") => "Filter clipboard...",
        (Lang::Uk, "clip_search_placeholder") => "Фільтр буфера...",

        (Lang::Ru, "clip_clear") => "Очистить",
        (Lang::En, "clip_clear") => "Clear",
        (Lang::Uk, "clip_clear") => "Очистити",

        (Lang::Ru, "clip_cleared") => "Буфер очищен",
        (Lang::En, "clip_cleared") => "Clipboard cleared",
        (Lang::Uk, "clip_cleared") => "Буфер очищено",

        (Lang::Ru, "clip_no_matches") => "Ничего не найдено",
        (Lang::En, "clip_no_matches") => "No matches found",
        (Lang::Uk, "clip_no_matches") => "Нічого не знайдено",

        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translations_exist_for_all_languages() {
        for lang in [Lang::Ru, Lang::En, Lang::Uk] {
            for key in [
                "tab_now",
                "tab_search",
                "tab_system",
                "tab_time",
                "tab_clip",
                "tab_settings",
                "check_updates",
                "clip_search_placeholder",
                "clip_clear",
                "clip_cleared",
                "clip_no_matches",
                "set_style",
                "style_liquid",
                "style_material",
                "style_spatial",
            ] {
                assert!(!tr(lang, key).is_empty());
            }
        }
    }
}
