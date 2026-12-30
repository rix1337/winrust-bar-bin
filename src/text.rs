//! What the program says, in English, German, French, Spanish and Russian. `[Text]` in the settings file overrides any of it.
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang { En, De, Fr, Es, Ru }

impl Lang {
    /// From "de", "de-AT" or "de_AT". Anything without a translation is English.
    pub fn from_code(code: &str) -> Lang {
        match code.trim().to_ascii_lowercase().split(['-', '_']).next().unwrap_or("") {
            "de" => Lang::De,
            "fr" => Lang::Fr,
            "es" => Lang::Es,
            "ru" => Lang::Ru,
            _ => Lang::En,
        }
    }
}

/// key, English, German, French, Spanish, Russian. `{}` is filled in, in order.
const TABLE: &[[&str; 6]] = &[
    ["Open", "Open Recycle Bin", "Papierkorb öffnen", "Ouvrir la Corbeille", "Abrir la Papelera", "Открыть корзину"],
    ["Empty", "Empty Recycle Bin", "Papierkorb leeren", "Vider la Corbeille", "Vaciar la Papelera", "Очистить корзину"],
    ["Configure", "Configure", "Einstellungen", "Configurer", "Configurar", "Настройки"],
    ["DoubleClick", "Double-click", "Doppelklick", "Double-clic", "Doble clic", "Двойной щелчок"],
    ["DoubleOpens", "Opens the bin", "Öffnet den Papierkorb", "Ouvre la Corbeille", "Abre la Papelera", "Открывает корзину"],
    ["DoubleEmpties", "Empties the bin", "Leert den Papierkorb", "Vide la Corbeille", "Vacía la Papelera", "Очищает корзину"],
    ["Confirm", "Ask before emptying", "Vor dem Leeren nachfragen", "Demander avant de vider", "Preguntar antes de vaciar", "Спрашивать перед очисткой"],
    ["Progress", "Show progress", "Fortschritt anzeigen", "Afficher la progression", "Mostrar el progreso", "Показывать ход очистки"],
    ["Sound", "Play sound", "Ton abspielen", "Émettre un son", "Reproducir sonido", "Звук при очистке"],
    ["Update", "Update speed", "Aktualisierung", "Fréquence de mise à jour", "Frecuencia de actualización", "Частота обновления"],
    ["Seconds", "Every {} s", "Alle {} s", "Toutes les {} s", "Cada {} s", "Каждые {} с"],
    ["FullAt", "Full at", "Voll ab", "Pleine à", "Llena con", "Полная при"],
    ["FullAuto", "The size Windows allows", "Von Windows erlaubte Größe", "La taille autorisée par Windows", "El tamaño que permite Windows", "Размер, заданный в Windows"],
    ["Startup", "Start with Windows", "Mit Windows starten", "Démarrer avec Windows", "Iniciar con Windows", "Запускать вместе с Windows"],
    ["Search", "Commands in WinRust search", "Befehle in der WinRust-Suche", "Commandes dans la recherche WinRust", "Comandos en la búsqueda de WinRust", "Команды в поиске WinRust"],
    ["Settings", "Open settings file", "Einstellungsdatei öffnen", "Ouvrir le fichier de réglages", "Abrir el archivo de ajustes", "Открыть файл настроек"],
    ["Icons", "Change icons", "Symbole ändern", "Changer les icônes", "Cambiar iconos", "Сменить значки"],
    ["IconEmpty", "Empty", "Leer", "Vide", "Vacía", "Пусто"],
    ["IconFull", "Full", "Voll", "Pleine", "Llena", "Полно"],
    ["Theme", "Load a theme folder…", "Design-Ordner laden…", "Charger un dossier de thème…", "Cargar una carpeta de tema…", "Загрузить папку с темой…"],
    ["LookAuto", "Built-in: match the bar", "Eingebaut: passend zur Leiste", "Intégrées : assorties à la barre", "Integrados: a juego con la barra", "Встроенные: под цвет панели"],
    ["LookColor", "Built-in: colored", "Eingebaut: farbig", "Intégrées : en couleur", "Integrados: en color", "Встроенные: цветные"],
    ["About", "About Bar Bin", "Über Bar Bin", "À propos de Bar Bin", "Acerca de Bar Bin", "О программе Bar Bin"],
    ["Exit", "Exit", "Beenden", "Quitter", "Salir", "Выход"],
    ["TipEmpty", "Recycle Bin: empty", "Papierkorb: leer", "Corbeille : vide", "Papelera: vacía", "Корзина: пусто"],
    ["Tip", "Recycle Bin: {} items, {} ({} %)", "Papierkorb: {} Elemente, {} ({} %)", "Corbeille : {} éléments, {} ({} %)", "Papelera: {} elementos, {} ({} %)", "Корзина: элементов {}, {} ({} %)"],
    ["TipOne", "Recycle Bin: 1 item, {} ({} %)", "Papierkorb: 1 Element, {} ({} %)", "Corbeille : 1 élément, {} ({} %)", "Papelera: 1 elemento, {} ({} %)", "Корзина: 1 элемент, {} ({} %)"],
    ["Welcome", "Start Bar Bin with Windows?\n\nThe icon is now in the tray. Double-click it to open the Recycle Bin, right-click it for everything else.", "Bar Bin mit Windows starten?\n\nDas Symbol ist jetzt im Infobereich. Doppelklick öffnet den Papierkorb, Rechtsklick zeigt alles andere.", "Démarrer Bar Bin avec Windows ?\n\nL'icône est maintenant dans la zone de notification. Double-cliquez pour ouvrir la Corbeille, faites un clic droit pour tout le reste.", "¿Iniciar Bar Bin con Windows?\n\nEl icono ya está en el área de notificación. Doble clic abre la Papelera, clic derecho muestra todo lo demás.", "Запускать Bar Bin вместе с Windows?\n\nЗначок уже в области уведомлений. Двойной щелчок открывает корзину, правая кнопка показывает всё остальное."],
    ["NoTheme", "No icons found. A theme is a folder with empty.ico, 25.ico, 50.ico, 75.ico and full.ico.", "Keine Symbole gefunden. Ein Design ist ein Ordner mit empty.ico, 25.ico, 50.ico, 75.ico und full.ico.", "Aucune icône trouvée. Un thème est un dossier avec empty.ico, 25.ico, 50.ico, 75.ico et full.ico.", "No se encontraron iconos. Un tema es una carpeta con empty.ico, 25.ico, 50.ico, 75.ico y full.ico.", "Значки не найдены. Тема — это папка с файлами empty.ico, 25.ico, 50.ico, 75.ico и full.ico."],
    ["Failed", "The Recycle Bin could not be emptied completely.", "Der Papierkorb konnte nicht vollständig geleert werden.", "La Corbeille n'a pas pu être vidée complètement.", "No se pudo vaciar la Papelera por completo.", "Не удалось полностью очистить корзину."],
    ["NotSaved", "The settings could not be saved:\n{}", "Die Einstellungen konnten nicht gespeichert werden:\n{}", "Les réglages n'ont pas pu être enregistrés :\n{}", "No se pudieron guardar los ajustes:\n{}", "Не удалось сохранить настройки:\n{}"],
];

fn builtin(row: &[&'static str; 6], l: Lang) -> &'static str {
    row[1 + l as usize]
}

/// Every key with its built-in text on one line, for the settings file.
pub fn defaults(l: Lang) -> Vec<(&'static str, String)> {
    TABLE.iter().map(|r| (r[0], builtin(r, l).replace('\n', "\\n"))).collect()
}

/// The text of `key` with each `{}` replaced by the next of `args`.
pub fn text(own: &BTreeMap<String, String>, l: Lang, key: &str, args: &[&str]) -> String {
    let pattern = match own.get(key) {
        Some(t) => t.replace("\\n", "\n"),
        None => TABLE.iter().find(|r| r[0] == key).map_or(key, |r| builtin(r, l)).to_string(),
    };
    let mut out = String::new();
    let mut args = args.iter();
    let mut parts = pattern.split("{}");
    out += parts.next().unwrap_or("");
    for p in parts {
        out += args.next().unwrap_or(&"");
        out += p;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_translation_is_there_and_takes_the_same_arguments() {
        for r in TABLE {
            for t in &r[1..] {
                assert!(!t.is_empty(), "{}", r[0]);
                assert_eq!(t.matches("{}").count(), r[1].matches("{}").count(), "{}: {t}", r[0]);
            }
        }
    }

    #[test]
    fn own_texts_win() {
        let own = BTreeMap::from([("Exit".to_string(), "Tschüss\\nda".to_string())]);
        assert_eq!(text(&own, Lang::De, "Exit", &[]), "Tschüss\nda");
        assert_eq!(text(&own, Lang::De, "Seconds", &["5"]), "Alle 5 s");
        assert_eq!(text(&own, Lang::from_code("de-AT"), "Tip", &["3", "1 MB", "2"]), "Papierkorb: 3 Elemente, 1 MB (2 %)");
        assert_eq!(Lang::from_code("ja"), Lang::En);
    }

    #[test]
    fn the_settings_file_keeps_a_text_on_one_line() {
        assert!(defaults(Lang::En).iter().all(|(_, t)| !t.contains('\n')));
    }
}
