//! Fereastra cu scurtături și „Despre Ratres”.

use super::*;

impl Ui {
    pub(super) fn show_shortcuts(&self) {
        let dialog = adw::ShortcutsDialog::new();
        let groups: [(&str, &[(&str, &str)]); 4] = [
            (
                t("Lucrurile", "Items"),
                &[
                    (t("Lucru nou", "New item"), "<Primary>n"),
                    (t("Fă o copie a lucrului ales (sau a celor alese)", "Copy the selected item (or items)"), "<Primary>d"),
                    (t("Editează lucrul ales (la Nume)", "Edit the selected item (Name)"), "F2"),
                    (t("Înapoi în listă", "Back to the list"), "Escape"),
                    (t("Prin listă", "Through the list"), "Up Down"),
                    (&crate::i18n::keys(t("Alege mai multe lucruri (sau Ctrl+clic, Shift+clic)", "Select several items (or Ctrl+click, Shift+click)")), "<Shift>Up <Shift>Down"),
                    (t("Alege toate lucrurile din listă", "Select all the items in the list"), "<Primary>a"),
                    (t("Șterge lucrurile alese (din listă)", "Delete the selected items (from the list)"), "Delete"),
                    (t("Anulează ultima ștergere sau schimbare mare", "Undo the last deletion or big change"), "<Primary>z"),
                ],
            ),
            (
                t("Căutarea, categoriile și locațiile", "Search, categories and locations"),
                &[
                    (t("Caută", "Search"), "<Primary>f"),
                    (t("Primul rezultat", "First result"), "Return"),
                    (t("Mergi la categoria 1…9", "Go to category 1…9"), "<Primary>1"),
                    (t("Redenumește categoria, subcategoria sau locația aleasă", "Rename the selected category, subcategory or location"), "<Shift>F2"),
                    (t("Meniul intrării alese în stânga", "The menu of the entry selected on the left"), "<Shift>F10"),
                    (t("Deschide categoria aleasă (subcategoriile)", "Expand the selected category (subcategories)"), "Right"),
                    (t("Strânge categoria aleasă", "Collapse the selected category"), "Left"),
                ],
            ),
            (
                t("Lista", "The list"),
                &[
                    (t("Găsește greșeli și sugerează categorii", "Find mistakes and suggest categories"), "<Primary>t"),
                    (t("Tipărește lucrurile afișate acum în listă", "Print the items the list shows now"), "<Primary>p"),
                    (t("Tipărește etichete cu cod QR", "Print QR code labels"), "<Primary><Shift>p"),
                    (t("Importă o listă", "Import a list"), "<Primary>o"),
                    (t("Exportă lista, cu pozele", "Export the list, with pictures"), "<Primary>e"),
                    (t("Exportă ca tabel (CSV)", "Export as a spreadsheet (CSV)"), "<Primary><Shift>e"),
                    (t("Exportă ca listă (JSON)", "Export as a list (JSON)"), "<Primary><Shift>j"),
                ],
            ),
            (
                t("Fereastra", "Window"),
                &[
                    (t("Meniul", "Menu"), "F10"),
                    (t("Mărește sau micșorează fereastra", "Maximize or restore the window"), "F11"),
                    (t("Ecran complet", "Full screen"), "<Shift>F11"),
                    (t("Documentația", "Documentation"), "F1"),
                    (t("Scurtăturile de taste", "Keyboard shortcuts"), "<Primary>question"),
                    (t("Închide Ratres", "Quit Ratres"), "<Primary>q"),
                ],
            ),
        ];
        for (title, items) in groups {
            let section = adw::ShortcutsSection::new(Some(title));
            for (label, accel) in items {
                section.add(adw::ShortcutsItem::new(label, accel));
            }
            dialog.add(section);
        }
        dialog.present(Some(&self.window));
    }

    pub(super) fn show_about(&self) {
        let about = adw::AboutDialog::builder()
            .application_name("Ratres")
            .application_icon("io.github.ThinkRoot99.Ratres")
            .version(env!("CARGO_PKG_VERSION"))
            .developer_name("ThinkRoot")
            .comments(t(
                "Evidența lucrurilor tale, hardware-ul mai întâi: ce ai și unde e. Construit de Claude AI, testat de ThinkRoot.",
                "Keep track of your things, hardware first: what you have and where it is. Built by Claude AI, tested by ThinkRoot.",
            ))
            .website("https://ratres.thinkopen.ro")
            .support_url("mailto:contact@thinkopen.ro")
            .issue_url("https://github.com/ThinkRoot99/Ratres/issues")
            .license_type(gtk::License::Gpl30)
            .build();
        about.present(Some(&self.window));
    }
}
