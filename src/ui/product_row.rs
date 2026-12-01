use crate::product::Product;
use gtk::prelude::*;
use gtk::{glib, Align, Box as GtkBox, Image, Label, ListBoxRow, Orientation};
use std::path::Path;

const IMAGE_SIZE: i32 = 48;

/// Construiește un rând al listei (imagine + text), portat din
/// ProductApp.ProductListRenderer (versiunea Java).
pub fn build_row(product: &Product, base_dir: &Path) -> ListBoxRow {
    let row = ListBoxRow::new();
    // Id-ul produsului e reținut pe rând ca să știm exact ce produs a fost
    // selectat, indiferent dacă lista curentă e filtrată de căutare.
    row.set_widget_name(&product.id.to_string());

    let hbox = GtkBox::new(Orientation::Horizontal, 10);
    hbox.set_margin_top(6);
    hbox.set_margin_bottom(6);
    hbox.set_margin_start(8);
    hbox.set_margin_end(8);

    let image = match &product.cale_imagine {
        Some(path) if base_dir.join(path).exists() => Image::from_file(base_dir.join(path)),
        _ => Image::from_icon_name("dialog-information-symbolic"),
    };
    image.set_pixel_size(IMAGE_SIZE);
    hbox.append(&image);

    let text_box = GtkBox::new(Orientation::Vertical, 3);

    let name_label = Label::new(None);
    name_label.set_markup(&format!("<b>{}</b>", glib::markup_escape_text(&product.produs)));
    name_label.set_halign(Align::Start);
    name_label.set_wrap(true);
    name_label.set_xalign(0.0);

    let box_label = Label::new(Some(&format!("Cutie: {}", product.cutie)));
    box_label.set_halign(Align::Start);

    let tags_label = Label::new(Some(&format!("Tag-uri: {}", product.tag_uri.join(", "))));
    tags_label.set_halign(Align::Start);
    tags_label.set_wrap(true);
    tags_label.set_xalign(0.0);

    text_box.append(&name_label);
    text_box.append(&box_label);
    text_box.append(&tags_label);

    hbox.append(&text_box);
    row.set_child(Some(&hbox));
    row
}
