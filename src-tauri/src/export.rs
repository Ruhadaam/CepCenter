use std::fs;
use std::path::Path;

use crate::error::AppError;
use crate::models::{ExportResult, MonthlyHistoryRow, Phone};

const PHONE_HEADERS: [&str; 21] = [
    "ID",
    "Durum",
    "IMEI",
    "Marka",
    "Model",
    "Depolama",
    "Renk",
    "Kondisyon",
    "Alış Fiyatı (TL)",
    "Alış Tarihi",
    "Alınan Kişi Ad",
    "Alınan Kişi Soyad",
    "Alınan Kişi TC",
    "Alış Notu",
    "Satış Fiyatı (TL)",
    "Satış Tarihi",
    "Satılan Kişi Ad",
    "Satılan Kişi Soyad",
    "Satılan Kişi TC",
    "Satış Notu",
    "Kâr (TL)",
];

fn status_label(status: &str) -> &'static str {
    if status == "SOLD" {
        "Satıldı"
    } else {
        "Stokta"
    }
}

fn atomic_write_bytes(target_path: &Path, bytes: &[u8]) -> Result<(), AppError> {
    if let Some(parent) = target_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| AppError::from_io("Dışa aktarma klasörü oluşturulamadı", e))?;
    }

    let file_name = target_path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| AppError::internal("EXPORT_NAME", "Geçersiz dosya adı", None))?;
    let tmp_path = target_path.with_file_name(format!(".tmp_{file_name}"));
    if tmp_path.exists() {
        let _ = fs::remove_file(&tmp_path);
    }

    if let Err(err) = fs::write(&tmp_path, bytes) {
        let _ = fs::remove_file(&tmp_path);
        return Err(AppError::from_io("Dışa aktarma dosyası yazılamadı", err));
    }

    if let Err(err) = fs::rename(&tmp_path, target_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(AppError::from_io("Dışa aktarma dosyası kaydedilemedi", err));
    }

    Ok(())
}

fn csv_escape(value: &str, neutralize_formula: bool) -> String {
    let mut sanitized = value.to_string();
    if neutralize_formula
        && sanitized
            .chars()
            .next()
            .is_some_and(|c| matches!(c, '=' | '+' | '@'))
    {
        sanitized.insert(0, '\'');
    }

    let needs_quotes = sanitized.contains(',')
        || sanitized.contains('"')
        || sanitized.contains('\n')
        || sanitized.contains('\r');
    if !needs_quotes {
        return sanitized;
    }

    let escaped = sanitized.replace('"', "\"\"");
    format!("\"{escaped}\"")
}

pub fn export_phones_csv(phones: &[Phone], target_path: &Path) -> Result<ExportResult, AppError> {
    let mut out = String::from("\u{FEFF}");
    let header_line = PHONE_HEADERS
        .iter()
        .map(|h| csv_escape(h, false))
        .collect::<Vec<_>>()
        .join(",");
    out.push_str(&header_line);
    out.push_str("\r\n");

    for phone in phones {
        let profit_str = match phone.sale_price {
            Some(sale) if phone.status == "SOLD" => format!("{:.2}", sale - phone.purchase_price),
            _ => String::new(),
        };
        let sale_price_str = phone
            .sale_price
            .map(|p| format!("{p:.2}"))
            .unwrap_or_default();
        let sold_at_str = phone.sold_at.as_deref().unwrap_or("");

        let cols = [
            (phone.id.to_string(), false),
            (status_label(&phone.status).to_string(), false),
            (phone.imei.clone(), true),
            (phone.brand.clone(), true),
            (phone.model.clone(), true),
            (phone.storage_gb.clone(), true),
            (phone.color.clone(), true),
            (phone.condition.clone(), true),
            (format!("{:.2}", phone.purchase_price), false),
            (phone.purchased_at.clone(), false),
            (phone.purchased_from_first_name.clone(), true),
            (phone.purchased_from_last_name.clone(), true),
            (phone.purchased_from_tc.clone(), true),
            (phone.notes.clone(), true),
            (sale_price_str, false),
            (sold_at_str.to_string(), false),
            (phone.sold_to_first_name.clone(), true),
            (phone.sold_to_last_name.clone(), true),
            (phone.sold_to_tc.clone(), true),
            (phone.sale_note.clone(), true),
            (profit_str, false),
        ];

        let line = cols
            .iter()
            .map(|(val, neutralize)| csv_escape(val, *neutralize))
            .collect::<Vec<_>>()
            .join(",");
        out.push_str(&line);
        out.push_str("\r\n");
    }

    atomic_write_bytes(target_path, out.as_bytes())?;

    let file_name = target_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("cepcenter_stok.csv")
        .to_string();

    Ok(ExportResult {
        format: "csv".to_string(),
        file_path: target_path.to_string_lossy().into_owned(),
        file_name,
        row_count: phones.len(),
    })
}

fn xml_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if (c as u32) < 0x20 && !matches!(c, '\t' | '\n' | '\r') => {}
            c => out.push(c),
        }
    }
    out
}

fn col_letter(idx: usize) -> String {
    let mut n = idx + 1;
    let mut chars = Vec::new();
    while n > 0 {
        let rem = (n - 1) % 26;
        chars.push((b'A' + rem as u8) as char);
        n = (n - 1) / 26;
    }
    chars.into_iter().rev().collect()
}

fn cell_ref(row: usize, col: usize) -> String {
    format!("{}{}", col_letter(col), row)
}

fn push_inline_str_cell(xml: &mut String, row: usize, col: usize, style: u8, val: &str) {
    let r = cell_ref(row, col);
    let escaped = xml_escape(val);
    let preserve = if escaped.starts_with(' ') || escaped.ends_with(' ') {
        " xml:space=\"preserve\""
    } else {
        ""
    };
    xml.push_str(&format!(
        "<c r=\"{r}\" s=\"{style}\" t=\"inlineStr\"><is><t{preserve}>{escaped}</t></is></c>"
    ));
}

fn push_num_cell(xml: &mut String, row: usize, col: usize, style: u8, val: f64) {
    let r = cell_ref(row, col);
    let clean = if val.is_finite() { val } else { 0.0 };
    xml.push_str(&format!("<c r=\"{r}\" s=\"{style}\"><v>{clean:.2}</v></c>"));
}

fn push_int_cell(xml: &mut String, row: usize, col: usize, style: u8, val: i64) {
    let r = cell_ref(row, col);
    xml.push_str(&format!("<c r=\"{r}\" s=\"{style}\"><v>{val}</v></c>"));
}

fn build_phones_sheet_xml(phones: &[Phone]) -> String {
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
         <worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">\n\
         <sheetViews><sheetView workbookViewId=\"0\"><pane ySplit=\"1\" topLeftCell=\"A2\" activePane=\"bottomLeft\" state=\"frozen\"/></sheetView></sheetViews>\n\
         <sheetFormatPr defaultRowHeight=\"19\"/>\n\
         <sheetData>\n",
    );

    xml.push_str("<row r=\"1\" ht=\"22\" customHeight=\"1\">");
    for (col_idx, header) in PHONE_HEADERS.iter().enumerate() {
        push_inline_str_cell(&mut xml, 1, col_idx, 1, header);
    }
    xml.push_str("</row>\n");

    for (idx, phone) in phones.iter().enumerate() {
        let row = idx + 2;
        xml.push_str(&format!("<row r=\"{row}\">"));
        push_int_cell(&mut xml, row, 0, 0, phone.id);
        push_inline_str_cell(&mut xml, row, 1, 0, status_label(&phone.status));
        push_inline_str_cell(&mut xml, row, 2, 0, &phone.imei);
        push_inline_str_cell(&mut xml, row, 3, 0, &phone.brand);
        push_inline_str_cell(&mut xml, row, 4, 0, &phone.model);
        push_inline_str_cell(&mut xml, row, 5, 0, &phone.storage_gb);
        push_inline_str_cell(&mut xml, row, 6, 0, &phone.color);
        push_inline_str_cell(&mut xml, row, 7, 0, &phone.condition);
        push_num_cell(&mut xml, row, 8, 2, phone.purchase_price);
        push_inline_str_cell(&mut xml, row, 9, 0, &phone.purchased_at);
        push_inline_str_cell(&mut xml, row, 10, 0, &phone.purchased_from_first_name);
        push_inline_str_cell(&mut xml, row, 11, 0, &phone.purchased_from_last_name);
        push_inline_str_cell(&mut xml, row, 12, 0, &phone.purchased_from_tc);
        push_inline_str_cell(&mut xml, row, 13, 0, &phone.notes);
        if let Some(sale_price) = phone.sale_price {
            push_num_cell(&mut xml, row, 14, 2, sale_price);
        } else {
            push_inline_str_cell(&mut xml, row, 14, 0, "");
        }
        push_inline_str_cell(&mut xml, row, 15, 0, phone.sold_at.as_deref().unwrap_or(""));
        push_inline_str_cell(&mut xml, row, 16, 0, &phone.sold_to_first_name);
        push_inline_str_cell(&mut xml, row, 17, 0, &phone.sold_to_last_name);
        push_inline_str_cell(&mut xml, row, 18, 0, &phone.sold_to_tc);
        push_inline_str_cell(&mut xml, row, 19, 0, &phone.sale_note);
        if let Some(sale_price) = phone.sale_price {
            if phone.status == "SOLD" {
                push_num_cell(&mut xml, row, 20, 2, sale_price - phone.purchase_price);
            } else {
                push_inline_str_cell(&mut xml, row, 20, 0, "");
            }
        } else {
            push_inline_str_cell(&mut xml, row, 20, 0, "");
        }
        xml.push_str("</row>\n");
    }

    xml.push_str("</sheetData></worksheet>");
    xml
}

fn build_history_sheet_xml(history: &[MonthlyHistoryRow]) -> String {
    let headers = [
        "Ay",
        "Alınan Adet",
        "Toplam Alış (TL)",
        "Satılan Adet",
        "Toplam Satış (TL)",
        "Satılan Maliyet (TL)",
        "Aylık Kâr (TL)",
    ];

    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
         <worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">\n\
         <sheetViews><sheetView workbookViewId=\"0\"><pane ySplit=\"1\" topLeftCell=\"A2\" activePane=\"bottomLeft\" state=\"frozen\"/></sheetView></sheetViews>\n\
         <sheetFormatPr defaultRowHeight=\"19\"/>\n\
         <sheetData>\n",
    );

    xml.push_str("<row r=\"1\" ht=\"22\" customHeight=\"1\">");
    for (col_idx, header) in headers.iter().enumerate() {
        push_inline_str_cell(&mut xml, 1, col_idx, 1, header);
    }
    xml.push_str("</row>\n");

    for (idx, row_data) in history.iter().enumerate() {
        let row = idx + 2;
        xml.push_str(&format!("<row r=\"{row}\">"));
        push_inline_str_cell(&mut xml, row, 0, 0, &row_data.month);
        push_int_cell(&mut xml, row, 1, 0, row_data.purchased_count);
        push_num_cell(&mut xml, row, 2, 2, row_data.purchased_total);
        push_int_cell(&mut xml, row, 3, 0, row_data.sold_count);
        push_num_cell(&mut xml, row, 4, 2, row_data.sold_revenue);
        push_num_cell(&mut xml, row, 5, 2, row_data.sold_cost);
        push_num_cell(&mut xml, row, 6, 2, row_data.profit);
        xml.push_str("</row>\n");
    }

    xml.push_str("</sheetData></worksheet>");
    xml
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn build_zip_store(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();

    for &(name, data) in files {
        let name_bytes = name.as_bytes();
        let crc = crc32(data);
        let size = data.len() as u32;
        let offset = out.len() as u32;

        // Local file header (PK\x03\x04)
        out.extend_from_slice(&0x0403_4B50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 filename flag
        out.extend_from_slice(&0u16.to_le_bytes()); // compression = STORE
        out.extend_from_slice(&0u16.to_le_bytes()); // mod time
        out.extend_from_slice(&0x5421u16.to_le_bytes()); // valid DOS date (2022-01-01)
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(data);

        // Central directory header (PK\x01\x02)
        central.extend_from_slice(&0x0201_4B50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes()); // version made by
        central.extend_from_slice(&20u16.to_le_bytes()); // version needed
        central.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 flag
        central.extend_from_slice(&0u16.to_le_bytes()); // STORE
        central.extend_from_slice(&0u16.to_le_bytes()); // mod time
        central.extend_from_slice(&0x5421u16.to_le_bytes()); // mod date
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra len
        central.extend_from_slice(&0u16.to_le_bytes()); // comment len
        central.extend_from_slice(&0u16.to_le_bytes()); // disk number start
        central.extend_from_slice(&0u16.to_le_bytes()); // internal file attr
        central.extend_from_slice(&0u32.to_le_bytes()); // external file attr
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name_bytes);
    }

    let central_offset = out.len() as u32;
    let central_size = central.len() as u32;
    let entry_count = files.len() as u16;

    out.extend_from_slice(&central);

    // End of central directory (PK\x05\x06)
    out.extend_from_slice(&0x0605_4B50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // disk number
    out.extend_from_slice(&0u16.to_le_bytes()); // start disk
    out.extend_from_slice(&entry_count.to_le_bytes());
    out.extend_from_slice(&entry_count.to_le_bytes());
    out.extend_from_slice(&central_size.to_le_bytes());
    out.extend_from_slice(&central_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // comment len

    out
}

pub fn export_phones_xlsx(
    phones: &[Phone],
    history: &[MonthlyHistoryRow],
    target_path: &Path,
) -> Result<ExportResult, AppError> {
    let content_types = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>
  <Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>
  <Override PartName="/xl/worksheets/sheet2.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>
  <Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>
</Types>"#;

    let root_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>
</Relationships>"#;

    let workbook = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
  <sheets>
    <sheet name="Cihazlar" sheetId="1" r:id="rId1"/>
    <sheet name="Aylık Özet" sheetId="2" r:id="rId2"/>
  </sheets>
</workbook>"#;

    let workbook_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet2.xml"/>
  <Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>
</Relationships>"#;

    let styles = r##"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
  <numFmts count="1">
    <numFmt numFmtId="164" formatCode="#,##0.00"/>
  </numFmts>
  <fonts count="2">
    <font><sz val="11"/><name val="Calibri"/></font>
    <font><b/><sz val="11"/><color rgb="FF1E1B4B"/><name val="Calibri"/></font>
  </fonts>
  <fills count="3">
    <fill><patternFill patternType="none"/></fill>
    <fill><patternFill patternType="gray125"/></fill>
    <fill><patternFill patternType="solid"><fgColor rgb="FFEEF2FF"/></patternFill></fill>
  </fills>
  <borders count="2">
    <border><left/><right/><top/><bottom/><diagonal/></border>
    <border><left/><right/><top/><bottom style="thin"><color rgb="FFC7D2FE"/></bottom><diagonal/></border>
  </borders>
  <cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>
  <cellXfs count="3">
    <xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>
    <xf numFmtId="0" fontId="1" fillId="2" borderId="1" xfId="0" applyFont="1" applyFill="1" applyBorder="1"/>
    <xf numFmtId="164" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>
  </cellXfs>
</styleSheet>"##;

    let sheet1 = build_phones_sheet_xml(phones);
    let sheet2 = build_history_sheet_xml(history);

    let archive = build_zip_store(&[
        ("[Content_Types].xml", content_types.as_bytes()),
        ("_rels/.rels", root_rels.as_bytes()),
        ("xl/workbook.xml", workbook.as_bytes()),
        ("xl/_rels/workbook.xml.rels", workbook_rels.as_bytes()),
        ("xl/styles.xml", styles.as_bytes()),
        ("xl/worksheets/sheet1.xml", sheet1.as_bytes()),
        ("xl/worksheets/sheet2.xml", sheet2.as_bytes()),
    ]);

    atomic_write_bytes(target_path, &archive)?;

    let file_name = target_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("cepcenter_stok.xlsx")
        .to_string();

    Ok(ExportResult {
        format: "xlsx".to_string(),
        file_path: target_path.to_string_lossy().into_owned(),
        file_name,
        row_count: phones.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_phone() -> Phone {
        Phone {
            id: 1,
            imei: "354829104728191".to_string(),
            brand: "Apple".to_string(),
            model: "iPhone 15 Pro".to_string(),
            storage_gb: "256 GB".to_string(),
            color: "Doğal Titanyum".to_string(),
            condition: "İkinci El".to_string(),
            purchase_price: 54000.0,
            purchased_at: "2026-12-01".to_string(),
            purchased_from: "Mehmet Kaya".to_string(),
            purchased_from_first_name: "Mehmet".to_string(),
            purchased_from_last_name: "Kaya".to_string(),
            purchased_from_tc: "12345678901".to_string(),
            notes: "=cmd('note'), \"test\"".to_string(),
            status: "SOLD".to_string(),
            sale_price: Some(61500.0),
            sold_at: Some("2026-12-02".to_string()),
            sold_to: "Şükrü Öz".to_string(),
            sold_to_first_name: "Şükrü".to_string(),
            sold_to_last_name: "Öz".to_string(),
            sold_to_tc: "98765432109".to_string(),
            sale_note: "Temiz".to_string(),
            created_at: "2026-12-01 10:00:00".to_string(),
            updated_at: "2026-12-02 12:00:00".to_string(),
        }
    }

    #[test]
    fn csv_export_writes_utf8_bom_turkish_text_and_safe_quoting() {
        let dir = std::env::temp_dir().join(format!("cepcenter_csv_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let csv_path = dir.join("test_export.csv");

        let phone = sample_phone();
        let result = export_phones_csv(&[phone], &csv_path).expect("export csv");
        assert_eq!(result.format, "csv");
        assert_eq!(result.row_count, 1);

        let content = fs::read_to_string(&csv_path).expect("read csv");
        assert!(content.starts_with('\u{FEFF}'));
        assert!(content.contains("354829104728191"));
        assert!(content.contains("Şükrü"));
        assert!(content.contains("7500.00"));
        assert!(content.contains("\"'=cmd('note'), \"\"test\"\"\""));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn xlsx_export_writes_valid_openxml_zip_package() {
        let dir = std::env::temp_dir().join(format!("cepcenter_xlsx_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let xlsx_path = dir.join("test_export.xlsx");

        let phone = sample_phone();
        let history = vec![MonthlyHistoryRow {
            month: "2026-12".to_string(),
            purchased_count: 1,
            purchased_total: 54000.0,
            sold_count: 1,
            sold_revenue: 61500.0,
            sold_cost: 54000.0,
            profit: 7500.0,
        }];

        let result = export_phones_xlsx(&[phone], &history, &xlsx_path).expect("export xlsx");
        assert_eq!(result.format, "xlsx");
        assert_eq!(result.row_count, 1);

        let bytes = fs::read(&xlsx_path).expect("read xlsx");
        assert!(bytes.starts_with(b"PK\x03\x04"));
        let eocd_pos = bytes.windows(4).rposition(|w| w == b"PK\x05\x06");
        assert!(eocd_pos.is_some());

        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("xl/worksheets/sheet1.xml"));
        assert!(text.contains("xl/worksheets/sheet2.xml"));
        assert!(text.contains("<t>354829104728191</t>"));
        assert!(text.contains("<t>Şükrü</t>"));

        let _ = fs::remove_dir_all(&dir);
    }
}
