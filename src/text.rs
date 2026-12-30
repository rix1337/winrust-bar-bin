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
    ["TipEmpty", "Recycle Bin: empty", "Papierkorb: leer", "Corbeille : vide", "Papelera: vacía", "Корзина: пусто"],
    ["Tip", "Recycle Bin: {} items, {} ({} %)", "Papierkorb: {} Elemente, {} ({} %)", "Corbeille : {} éléments, {} ({} %)", "Papelera: {} elementos, {} ({} %)", "Корзина: элементов {}, {} ({} %)"],
    ["TipOne", "Recycle Bin: 1 item, {} ({} %)", "Papierkorb: 1 Element, {} ({} %)", "Corbeille : 1 élément, {} ({} %)", "Papelera: 1 elemento, {} ({} %)", "Корзина: 1 элемент, {} ({} %)"],
    ["Welcome", "Start Bar Bin with Windows?\n\nThe icon is now in the tray. Click it to see what is in the Recycle Bin, double-click it to empty it.", "Bar Bin mit Windows starten?\n\nDas Symbol ist jetzt im Infobereich. Ein Klick zeigt, was im Papierkorb ist, ein Doppelklick leert ihn.", "Démarrer Bar Bin avec Windows ?\n\nL'icône est maintenant dans la zone de notification. Un clic montre le contenu de la Corbeille, un double-clic la vide.", "¿Iniciar Bar Bin con Windows?\n\nEl icono ya está en el área de notificación. Un clic muestra lo que hay en la Papelera, un doble clic la vacía.", "Запускать Bar Bin вместе с Windows?\n\nЗначок уже в области уведомлений. Щелчок показывает, что в корзине, двойной щелчок очищает её."],
    ["Clean", "Disk Cleanup", "Datenträgerbereinigung", "Nettoyage de disque", "Liberar espacio", "Очистка диска"],
    ["Optimize", "Optimize drives", "Laufwerke optimieren", "Optimiser les lecteurs", "Optimizar unidades", "Оптимизация дисков"],
    ["Title", "Recycle Bin", "Papierkorb", "Corbeille", "Papelera", "Корзина"],
    ["Sum", "{} items · {}", "{} Elemente · {}", "{} éléments · {}", "{} elementos · {}", "элементов: {} · {}"],
    ["SumOne", "1 item · {}", "1 Element · {}", "1 élément · {}", "1 elemento · {}", "1 элемент · {}"],
    ["Nothing", "The bin is empty", "Der Papierkorb ist leer", "La Corbeille est vide", "La Papelera está vacía", "Корзина пуста"],
    ["Looking", "Looking…", "Wird gelesen…", "Lecture…", "Leyendo…", "Чтение…"],
    ["Folders", "Folders", "Ordner", "Dossiers", "Carpetas", "Папки"],
    ["Other", "Other types", "Andere Typen", "Autres types", "Otros tipos", "Другие типы"],
    ["OpenShort", "Open", "Öffnen", "Ouvrir", "Abrir", "Открыть"],
    ["EmptyShort", "Empty", "Leeren", "Vider", "Vaciar", "Очистить"],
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
        let own = BTreeMap::from([("Open".to_string(), "Tschüss\\nda".to_string())]);
        assert_eq!(text(&own, Lang::De, "Open", &[]), "Tschüss\nda");
        assert_eq!(text(&own, Lang::De, "Empty", &[]), "Papierkorb leeren");
        assert_eq!(text(&own, Lang::from_code("de-AT"), "Tip", &["3", "1 MB", "2"]), "Papierkorb: 3 Elemente, 1 MB (2 %)");
        assert_eq!(Lang::from_code("ja"), Lang::En);
    }

    #[test]
    fn the_settings_file_keeps_a_text_on_one_line() {
        assert!(defaults(Lang::En).iter().all(|(_, t)| !t.contains('\n')));
    }
}
