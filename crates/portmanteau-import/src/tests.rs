use super::*;
use portmanteau_core::{InlineContent, InlineMark, RichParagraph};
use std::io::Write;

fn opts() -> ImportOptions {
    ImportOptions::default()
}

fn text_of(paragraph: &RichParagraph) -> String {
    paragraph
        .content
        .iter()
        .map(|item| match item {
            InlineContent::Text(run) => run.text.clone(),
            InlineContent::HardBreak => "\n".into(),
            InlineContent::Image(_) => "[image]".into(),
            InlineContent::Note(_) => String::new(),
        })
        .collect()
}

fn styles_of(imported: &Imported) -> Vec<String> {
    imported
        .documents
        .iter()
        .flat_map(|d| d.content.paragraphs.iter().map(|p| p.style_id.clone()))
        .collect()
}

fn fountain(source: &str) -> Imported {
    import(ImportFormat::Fountain, source.as_bytes(), &opts()).expect("fountain imports")
}

fn has_warning(imported: &Imported, needle: &str) -> bool {
    imported.warnings.iter().any(|w| w.contains(needle))
}

// ---------------------------------------------------------------------------
// Detection
// ---------------------------------------------------------------------------

#[test]
fn format_is_detected_from_the_extension_then_from_the_bytes() {
    let by = |name: &str| detect(Some(Path::new(name)), b"");
    assert_eq!(by("a.fountain"), Some(ImportFormat::Fountain));
    assert_eq!(by("a.FDX"), Some(ImportFormat::Fdx));
    assert_eq!(by("a.docx"), Some(ImportFormat::Docx));
    assert_eq!(by("a.txt"), Some(ImportFormat::PlainText));
    assert_eq!(by("a.pdf"), None);
    assert_eq!(detect(None, b"PK\x03\x04rest"), Some(ImportFormat::Docx));
    assert_eq!(detect(None, b"<?xml?><FinalDraft DocumentType=\"Script\">"), Some(ImportFormat::Fdx));
    assert_eq!(detect(None, b"just words"), None);
}

// ---------------------------------------------------------------------------
// Fountain
// ---------------------------------------------------------------------------

const SPEC_SAMPLE: &str = "Title:
    _**BRICK & STEEL**_
    _**FULL RETIRED**_
Credit: Written by
Author: Stu Maschwitz
Source: Story by KTM
Draft date: 1/20/2012
Contact:
    Next Level Productions
    1588 Mission Dr.

# ACT ONE
= Steel arrives.

EXT. BRICK'S PATIO - DAY #12A#

A gorgeous day.  The sun is shining.
It is *very* quiet. [[check this]]

INT. TRAILER HOME - DAY

MARA (V.O.)
(quietly)
Hello there.
Second line.

SMASH CUT TO:

> BURN TO PINK.

.SNIPER SCOPE POV

@McCLANE
Yippee.

!SCANNING THE AREA

FADE OUT.
";

#[test]
fn the_fountain_title_page_becomes_metadata_not_action() {
    let imported = fountain(SPEC_SAMPLE);
    assert_eq!(imported.title.as_deref(), Some("BRICK & STEEL FULL RETIRED"));
    assert_eq!(imported.author.as_deref(), Some("Stu Maschwitz"));
    let all: String = imported.documents[0].content.paragraphs.iter().map(text_of).collect();
    assert!(!all.contains("Draft date") && !all.contains("Mission Dr"));
    assert_eq!(imported.draft_date.as_deref(), Some("1/20/2012"));
    assert_eq!(imported.contact.as_deref(), Some("Next Level Productions\n1588 Mission Dr."));
    assert!(has_warning(&imported, "Source"), "{:?}", imported.warnings);
    assert!(!imported.warnings.iter().any(|w| w.contains("Contact")), "{:?}", imported.warnings);
}

#[test]
fn a_sectioned_fountain_script_is_cut_into_scenes_with_the_act_on_the_first() {
    let imported = fountain(SPEC_SAMPLE);
    assert!(imported.documents.len() > 1, "the # section is cut into its scenes");
    let doc = &imported.documents[0];
    assert_eq!(doc.content.paragraphs[0].style_id, "act", "the section's title is an act line on its first scene");
    assert_eq!(text_of(&doc.content.paragraphs[0]), "ACT ONE");
    assert_eq!(doc.synopsis, "Steel arrives.");
}

#[test]
fn fountain_elements_follow_the_spec() {
    // Read as one document (no scene splitting) to see every element in order.
    let imported = import(
        ImportFormat::Fountain,
        SPEC_SAMPLE.as_bytes(),
        &ImportOptions { split: Split::Never, ..opts() },
    )
    .unwrap();
    assert_eq!(imported.documents.len(), 1, "no splitting asked for");
    let doc = &imported.documents[0];

    let got: Vec<(String, String)> = doc
        .content
        .paragraphs
        .iter()
        .map(|p| (p.style_id.clone(), text_of(p)))
        .collect();
    let kinds: Vec<&str> = got.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(
        kinds,
        [
            "scene-heading", "action", "scene-heading", "character", "parenthetical", "dialogue",
            "transition", "transition", "scene-heading", "character", "dialogue", "action",
            "transition",
        ],
        "{got:#?}"
    );
    assert_eq!(got[0].1, "EXT. BRICK'S PATIO - DAY", "scene number is stripped");
    assert_eq!(got[1].1, "A gorgeous day.  The sun is shining.\nIt is very quiet.", "note removed");
    assert_eq!(got[3].1, "MARA (V.O.)");
    assert_eq!(got[5].1, "Hello there.\nSecond line.", "dialogue lines are kept");
    assert_eq!(got[7].1, "BURN TO PINK.");
    assert_eq!(got[8].1, "SNIPER SCOPE POV");
    assert_eq!(got[9].1, "McCLANE", "@ forces a character");
    assert_eq!(got[11].1, "SCANNING THE AREA", "! forces action and is dropped");
    assert!(has_warning(&imported, "1 script note not imported"));
}

#[test]
fn fountain_emphasis_becomes_marks() {
    let imported = fountain("A **loud** and _underlined_ word, ***both***.");
    let paragraph = &imported.documents[0].content.paragraphs[0];
    let marked = |text: &str| {
        paragraph.content.iter().find_map(|item| match item {
            InlineContent::Text(run) if run.text == text => Some(run.marks.clone()),
            _ => None,
        })
    };
    assert_eq!(marked("loud"), Some(vec![InlineMark::Bold]));
    assert_eq!(marked("underlined"), Some(vec![InlineMark::Underline]));
    assert!(marked("both").is_some_and(|m| m.contains(&InlineMark::Bold) && m.contains(&InlineMark::Italic)));
}

#[test]
fn fountain_boneyard_is_removed_but_an_unclosed_one_is_just_text() {
    let imported = fountain("Before /* a deleted\nspan across lines */ after.");
    assert_eq!(text_of(&imported.documents[0].content.paragraphs[0]), "Before  after.");
    let unclosed = fountain("Keep /* this and everything after it");
    assert!(text_of(&unclosed.documents[0].content.paragraphs[0]).contains("this and everything"));
}

#[test]
fn fountain_without_a_title_page_starts_straight_in() {
    let imported = fountain("INT. KITCHEN - NIGHT\n\nMARA\nWho is there?\n");
    assert_eq!(imported.title, None);
    assert_eq!(styles_of(&imported), ["scene-heading", "character", "dialogue"]);
}

#[test]
fn fountain_sections_split_only_when_asked() {
    let source = "# One\n\nINT. A - DAY\n\n## beat\n\nAction.\n\n# Two\n\nINT. B - DAY\n";
    let split = fountain(source);
    assert_eq!(split.documents.len(), 2, "one scene document per section here");
    assert_eq!(split.documents[1].title, "INT. B - DAY");
    assert!(has_warning(&split, "1 outline marker not imported"), "{:?}", split.warnings);

    let whole = import(
        ImportFormat::Fountain,
        source.as_bytes(),
        &ImportOptions { split: Split::Never, ..opts() },
    )
    .unwrap();
    assert_eq!(whole.documents.len(), 1);
    assert_eq!(whole.documents[0].content.paragraphs.len(), 3);
    assert!(has_warning(&whole, "3 outline markers not imported"), "{:?}", whole.warnings);
}

#[test]
fn fountain_dual_dialogue_is_carried_and_centred_text_is_reported() {
    let imported = fountain("BRICK\nScrew retirement.\n\nSTEEL ^\nAgreed.\n\n> THE END <\n");
    assert!(!has_warning(&imported, "Dual dialogue"), "it is carried now");
    assert!(has_warning(&imported, "Centred text"));
    let kinds = styles_of(&imported);
    assert_eq!(kinds.iter().filter(|k| *k == "character").count(), 1);
    assert_eq!(kinds.iter().filter(|k| *k == "dual-character").count(), 1);
}

#[test]
fn windows_1252_fountain_is_decoded_and_reported() {
    let mut bytes = b"INT. CAF".to_vec();
    bytes.push(0xC9);
    bytes.extend(b" - DAY\n\nMARA\n");
    bytes.push(0x93);
    bytes.extend(b"Hello");
    bytes.push(0x94);
    bytes.push(b'\n');
    let imported = import(ImportFormat::Fountain, &bytes, &opts()).unwrap();
    let doc = &imported.documents[0].content.paragraphs;
    assert_eq!(text_of(&doc[0]), "INT. CAFÉ - DAY");
    assert_eq!(text_of(&doc[2]), "“Hello”");
    assert!(has_warning(&imported, "Windows-1252"));
}

#[test]
fn an_empty_file_is_an_error_not_a_blank_document() {
    for format in [ImportFormat::Fountain, ImportFormat::PlainText] {
        assert!(import(format, b"   \n\n  ", &opts()).is_err(), "{format:?}");
    }
}

// ---------------------------------------------------------------------------
// Plain text
// ---------------------------------------------------------------------------

#[test]
fn plain_text_rejoins_hard_wrapped_lines_into_paragraphs() {
    let text = "The tide went\nout that morning.\n\nA second paragraph.\n";
    let imported = import(ImportFormat::PlainText, text.as_bytes(), &opts()).unwrap();
    let paragraphs = &imported.documents[0].content.paragraphs;
    assert_eq!(paragraphs.len(), 2);
    assert_eq!(text_of(&paragraphs[0]), "The tide went out that morning.");
    assert!(paragraphs.iter().all(|p| p.style_id == "body"));
}

#[test]
fn plain_text_without_blank_lines_is_one_paragraph_per_line() {
    let imported = import(ImportFormat::PlainText, b"One\nTwo\nThree", &opts()).unwrap();
    assert_eq!(imported.documents[0].content.paragraphs.len(), 3);
}

#[test]
fn plain_text_chapters_split_into_documents_titled_by_their_heading() {
    let text = "Prologue\n\nIt began.\n\nChapter 1: The Tide\n\nOut it went.\n\nCHAPTER TWO\n\nAnd back.\n";
    let imported = import(ImportFormat::PlainText, text.as_bytes(), &opts()).unwrap();
    let titles: Vec<&str> = imported.documents.iter().map(|d| d.title.as_str()).collect();
    assert_eq!(titles, ["Prologue", "Chapter 1: The Tide", "CHAPTER TWO"]);
    assert_eq!(text_of(&imported.documents[1].content.paragraphs[0]), "Out it went.");

    let whole = import(
        ImportFormat::PlainText,
        text.as_bytes(),
        &ImportOptions { split: Split::Never, ..opts() },
    )
    .unwrap();
    assert_eq!(whole.documents.len(), 1);
    assert_eq!(whole.documents[0].content.paragraphs.len(), 6);
}

#[test]
fn a_lone_number_is_a_list_but_several_are_chapters() {
    let one = import(ImportFormat::PlainText, b"Intro text.\n\n1.\n\nSome item.\n", &opts()).unwrap();
    assert_eq!(one.documents.len(), 1);
    let several = import(
        ImportFormat::PlainText,
        b"I.\n\nFirst chapter text.\n\nII.\n\nSecond chapter text.\n",
        &opts(),
    )
    .unwrap();
    assert_eq!(several.documents.len(), 2);
}

#[test]
fn prose_that_merely_mentions_a_chapter_is_not_split() {
    let text = "Chapter one of the manual explains the process in considerable detail, with examples.\n\nMore.\n";
    let imported = import(ImportFormat::PlainText, text.as_bytes(), &opts()).unwrap();
    assert_eq!(imported.documents.len(), 1);
}

#[test]
fn plain_text_can_be_read_as_a_screenplay() {
    let imported = import(
        ImportFormat::PlainText,
        b"INT. HARBOUR - DAWN\n\nMARA\nWe missed the tide.\n",
        &ImportOptions { medium: Some(Medium::Screenplay), ..opts() },
    )
    .unwrap();
    assert_eq!(styles_of(&imported), ["scene-heading", "character", "dialogue"]);
}

// ---------------------------------------------------------------------------
// Final Draft
// ---------------------------------------------------------------------------

const FDX: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<FinalDraft DocumentType="Script" Template="No" Version="2">
  <Content>
    <Paragraph Type="Scene Heading"><SceneProperties Length="1/8"/><Text>INT. KITCHEN - DAY</Text></Paragraph>
    <Paragraph Type="Action"><Text>Mara </Text><Text Style="Bold+Italic">freezes</Text><Text>.</Text></Paragraph>
    <Paragraph Type="Action"><Text></Text></Paragraph>
    <Paragraph Type="General">
      <DualDialogue>
        <Paragraph Type="Character"><Text>MARA</Text></Paragraph>
        <Paragraph Type="Dialogue"><Text>Now.</Text></Paragraph>
      </DualDialogue>
    </Paragraph>
    <Paragraph Type="Mystery Type"><Text>Who knows.</Text></Paragraph>
    <Paragraph Type="General">
      <Text>Noted.</Text>
      <ScriptNote><Paragraph><Text>private remark</Text></Paragraph></ScriptNote>
    </Paragraph>
    <Paragraph Type="Action"><Text>Photo</Text><Image>AAAA</Image></Paragraph>
  </Content>
  <TitlePage>
    <Content>
      <Paragraph Alignment="Center"><Text>THE SALT ROAD</Text></Paragraph>
      <Paragraph Alignment="Center"><Text>Written by</Text></Paragraph>
      <Paragraph Alignment="Center"><Text>Ada Marlowe</Text></Paragraph>
    </Content>
  </TitlePage>
</FinalDraft>"#;

#[test]
fn fdx_imports_known_types_marks_and_the_title_page() {
    let imported = import(ImportFormat::Fdx, FDX.as_bytes(), &opts()).unwrap();
    assert_eq!(imported.title.as_deref(), Some("THE SALT ROAD"));
    assert_eq!(imported.author.as_deref(), Some("Ada Marlowe"));
    let doc = &imported.documents[0].content.paragraphs;
    assert_eq!(
        doc.iter().map(|p| p.style_id.as_str()).collect::<Vec<_>>(),
        ["scene-heading", "action", "character", "dialogue", "general", "general", "action"]
    );
    let freezes = doc[1].content.iter().find_map(|item| match item {
        InlineContent::Text(run) if run.text == "freezes" => Some(run.marks.clone()),
        _ => None,
    });
    assert_eq!(freezes, Some(vec![InlineMark::Bold, InlineMark::Italic]));
    // Title-page paragraphs are not part of the script.
    assert!(!doc.iter().any(|p| text_of(p).contains("Ada Marlowe")));
}

#[test]
fn fdx_does_not_fail_on_unknown_types_images_or_notes() {
    let imported = import(ImportFormat::Fdx, FDX.as_bytes(), &opts()).unwrap();
    assert!(has_warning(&imported, "Mystery Type"), "{:?}", imported.warnings);
    assert!(has_warning(&imported, "1 embedded image not imported"));
    assert!(has_warning(&imported, "1 script note not imported"));
    // The note's own paragraph must not leak into the script text.
    let all: String = imported.documents[0].content.paragraphs.iter().map(text_of).collect();
    assert!(!all.contains("private remark"));
}

#[test]
fn fdx_newline_inside_text_is_a_line_break() {
    let fdx = "<FinalDraft><Content><Paragraph Type=\"Dialogue\"><Text>First line\nSecond line</Text></Paragraph><Paragraph Type=\"Action\"><Text>Out</Text><Text>\n</Text><Text Style=\"Italic\">in</Text></Paragraph></Content></FinalDraft>";
    let imported = import(ImportFormat::Fdx, fdx.as_bytes(), &opts()).unwrap();
    let paragraphs = &imported.documents[0].content.paragraphs;
    assert_eq!(paragraphs.len(), 2);
    assert_eq!(text_of(&paragraphs[0]), "First line\nSecond line");
    assert_eq!(paragraphs[0].content.iter().filter(|i| matches!(i, InlineContent::HardBreak)).count(), 1);
    assert_eq!(text_of(&paragraphs[1]), "Out\nin");
}

#[test]
fn fountain_lines_inside_one_paragraph_are_line_breaks() {
    let imported = import(
        ImportFormat::Fountain,
        b"INT. ROOM - DAY\n\nShe waits.\nThe kettle sings.\n",
        &opts(),
    )
    .unwrap();
    let action = imported.documents[0]
        .content
        .paragraphs
        .iter()
        .find(|p| p.style_id == "action")
        .unwrap();
    assert!(action.content.iter().any(|i| matches!(i, InlineContent::HardBreak)));
    assert_eq!(text_of(action), "She waits.\nThe kettle sings.");
}

#[test]
fn fdx_rejects_files_that_are_not_final_draft() {
    assert!(import(ImportFormat::Fdx, b"<html><body/></html>", &opts()).is_err());
    assert!(import(ImportFormat::Fdx, b"not xml at all", &opts()).is_err());
}

// ---------------------------------------------------------------------------
// Word
// ---------------------------------------------------------------------------

fn docx(styles: Option<&str>, core: Option<&str>, body: &str) -> Vec<u8> {
    let mut buffer = Vec::new();
    {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut buffer));
        let options = zip::write::SimpleFileOptions::default();
        let mut put = |name: &str, text: &str| {
            zip.start_file(name, options).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        };
        put(
            "word/document.xml",
            &format!(
                r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}</w:body></w:document>"#
            ),
        );
        if let Some(styles) = styles {
            put(
                "word/styles.xml",
                &format!(r#"<?xml version="1.0"?><w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">{styles}</w:styles>"#),
            );
        }
        if let Some(core) = core {
            put("docProps/core.xml", core);
        }
        zip.finish().unwrap();
    }
    buffer
}

fn p(style: Option<&str>, runs: &str) -> String {
    let properties = style
        .map(|s| format!(r#"<w:pPr><w:pStyle w:val="{s}"/></w:pPr>"#))
        .unwrap_or_default();
    format!("<w:p>{properties}{runs}</w:p>")
}

fn r(text: &str) -> String {
    format!(r#"<w:r><w:t xml:space="preserve">{text}</w:t></w:r>"#)
}

const STYLES: &str = r#"
<w:style w:type="paragraph" w:styleId="Titulo1"><w:name w:val="heading 1"/></w:style>
<w:style w:type="paragraph" w:styleId="MyChapter"><w:name w:val="My Chapter"/><w:basedOn w:val="Titulo1"/></w:style>
<w:style w:type="paragraph" w:styleId="Outlined"><w:name w:val="Odd"/><w:pPr><w:outlineLvl w:val="1"/></w:pPr></w:style>
<w:style w:type="paragraph" w:styleId="Titel"><w:name w:val="Title"/></w:style>"#;

#[test]
fn word_headings_are_found_through_styles_xml_and_split_into_chapters() {
    let body = [
        p(Some("Titel"), &r("The Salt Road")),
        p(None, &r("Preface text.")),
        p(Some("Titulo1"), &r("Chapter One")),
        p(None, &r("First.")),
        p(Some("MyChapter"), &r("Chapter Two")), // inherits heading 1 via basedOn
        p(None, &r("Second.")),
        p(Some("Outlined"), &r("A subheading")), // outline level 2: stays inside
        p(None, &r("Third.")),
    ]
    .concat();
    let imported = import(
        ImportFormat::Docx,
        &docx(Some(STYLES), None, &body),
        &opts(),
    )
    .unwrap();
    assert_eq!(imported.title.as_deref(), Some("The Salt Road"));
    let titles: Vec<&str> = imported.documents.iter().map(|d| d.title.as_str()).collect();
    assert_eq!(titles, ["", "Chapter One", "Chapter Two"], "preface, then two chapters");
    let two = &imported.documents[2].content.paragraphs;
    assert_eq!(
        two.iter().map(|p| (p.style_id.as_str(), text_of(p))).collect::<Vec<_>>(),
        [
            ("body", "Second.".to_string()),
            ("chapter-heading", "A subheading".to_string()),
            ("body", "Third.".to_string()),
        ]
    );
}

#[test]
fn word_split_never_keeps_one_document_with_headings_inside() {
    let body = [p(Some("Titulo1"), &r("One")), p(None, &r("a")), p(Some("Titulo1"), &r("Two")), p(None, &r("b"))].concat();
    let imported = import(
        ImportFormat::Docx,
        &docx(Some(STYLES), None, &body),
        &ImportOptions { split: Split::Never, ..opts() },
    )
    .unwrap();
    assert_eq!(imported.documents.len(), 1);
    assert_eq!(imported.documents[0].content.paragraphs.len(), 4);
}

#[test]
fn word_marks_breaks_and_core_properties_are_read() {
    let core = r#"<cp:coreProperties xmlns:cp="a" xmlns:dc="b"><dc:title>Core Title</dc:title><dc:creator>Core Author</dc:creator></cp:coreProperties>"#;
    let runs = format!(
        "{}{}{}{}",
        r#"<w:r><w:rPr><w:b/><w:i w:val="0"/></w:rPr><w:t>bold</w:t></w:r>"#,
        r#"<w:r><w:rPr><w:rStyle w:val="Emphasis"/></w:rPr><w:t> em</w:t></w:r>"#,
        r#"<w:r><w:br/><w:t>next line</w:t></w:r>"#,
        r#"<w:r><w:br w:type="page"/><w:t> same page</w:t></w:r>"#,
    );
    let imported = import(
        ImportFormat::Docx,
        &docx(None, Some(core), &p(None, &runs)),
        &opts(),
    )
    .unwrap();
    assert_eq!(imported.title.as_deref(), Some("Core Title"));
    assert_eq!(imported.author.as_deref(), Some("Core Author"));
    let paragraph = &imported.documents[0].content.paragraphs[0];
    assert_eq!(text_of(paragraph), "bold em\nnext line same page");
    let marks = |text: &str| {
        paragraph.content.iter().find_map(|item| match item {
            InlineContent::Text(run) if run.text == text => Some(run.marks.clone()),
            _ => None,
        })
    };
    assert_eq!(marks("bold"), Some(vec![InlineMark::Bold]), "w:i w:val=0 is off");
    assert_eq!(marks(" em"), Some(vec![InlineMark::Italic]));
}

#[test]
fn word_emphasis_from_styles_is_kept_as_inline_marks() {
    // Italic comes from the paragraph style, underline and bold from a character
    // style, strike-through from the run itself; a style's `basedOn` chain counts.
    let styles = r#"
<w:style w:type="paragraph" w:styleId="Quote"><w:name w:val="Quote"/><w:rPr><w:i/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Deep"><w:name w:val="Deep"/><w:basedOn w:val="Quote"/></w:style>
<w:style w:type="character" w:styleId="Loud"><w:name w:val="Loud"/><w:rPr><w:b/><w:u w:val="single"/></w:rPr></w:style>"#;
    let runs = format!(
        "{}{}{}",
        r#"<w:r><w:t>plain</w:t></w:r>"#,
        r#"<w:r><w:rPr><w:rStyle w:val="Loud"/></w:rPr><w:t> loud</w:t></w:r>"#,
        r#"<w:r><w:rPr><w:strike/><w:i w:val="0"/></w:rPr><w:t> struck</w:t></w:r>"#,
    );
    let imported = import(ImportFormat::Docx, &docx(Some(styles), None, &p(Some("Deep"), &runs)), &opts()).unwrap();
    let paragraph = &imported.documents[0].content.paragraphs[0];
    let marks = |text: &str| {
        paragraph.content.iter().find_map(|item| match item {
            InlineContent::Text(run) if run.text == text => Some(run.marks.clone()),
            _ => None,
        })
    };
    assert_eq!(marks("plain"), Some(vec![InlineMark::Italic]), "from the paragraph style, through basedOn");
    let loud = marks(" loud").unwrap();
    assert!(loud.contains(&InlineMark::Italic) && loud.contains(&InlineMark::Bold) && loud.contains(&InlineMark::Underline));
    assert_eq!(marks(" struck"), Some(vec![InlineMark::Strikethrough]), "the run turns italic off");
}

#[test]
fn word_line_breaks_are_kept_and_page_breaks_are_not() {
    let runs = format!(
        "{}{}{}{}",
        r#"<w:r><w:t>one</w:t><w:br/><w:t>two</w:t></w:r>"#,
        r#"<w:r><w:br w:type="textWrapping"/><w:t>three</w:t></w:r>"#,
        r#"<w:r><w:cr/><w:t>four</w:t></w:r>"#,
        r#"<w:r><w:br w:type="page"/><w:t>five</w:t></w:r>"#,
    );
    let imported = import(ImportFormat::Docx, &docx(None, None, &p(None, &runs)), &opts()).unwrap();
    let paragraph = &imported.documents[0].content.paragraphs[0];
    assert_eq!(text_of(paragraph), "one\ntwo\nthree\nfourfive");
    assert_eq!(paragraph.content.iter().filter(|i| matches!(i, InlineContent::HardBreak)).count(), 3);
}

#[test]
fn a_word_paragraph_with_a_border_comes_in_boxed() {
    let body = format!(
        "{}{}",
        r#"<w:p><w:pPr><w:pBdr><w:top w:val="single" w:sz="6"/></w:pBdr></w:pPr><w:r><w:t>Boxed</w:t></w:r></w:p>"#,
        p(None, &r("Plain")),
    );
    let imported = import(ImportFormat::Docx, &docx(None, None, &body), &opts()).unwrap();
    let paragraphs = &imported.documents[0].content.paragraphs;
    assert!(paragraphs[0].border);
    assert!(!paragraphs[1].border);
}

#[test]
fn word_text_boxes_are_not_duplicated_and_losses_are_reported() {
    let textbox = r#"<w:r><w:pict><w:txbxContent><w:p><w:r><w:t>inside the box</w:t></w:r></w:p></w:txbxContent></w:pict></w:r>"#;
    let body = [
        p(None, &format!("{}{}", r("Outer text."), textbox)),
        p(None, &format!("{}{}", r("Note"), r#"<w:r><w:footnoteReference w:id="2"/></w:r>"#)),
        p(None, r#"<w:r><w:drawing/></w:r><w:r><w:t>Picture caption</w:t></w:r>"#),
        r#"<w:tbl><w:tr><w:tc><w:p><w:r><w:t>cell</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#.to_string(),
    ]
    .concat();
    let imported = import(ImportFormat::Docx, &docx(None, None, &body), &opts()).unwrap();
    let texts: Vec<String> = imported.documents[0].content.paragraphs.iter().map(text_of).collect();
    assert_eq!(texts.iter().filter(|t| t.contains("inside the box")).count(), 1, "{texts:?}");
    assert_eq!(texts[0], "Outer text.");
    assert!(has_warning(&imported, "1 footnote or endnote not imported"));
    assert!(has_warning(&imported, "1 image not imported"));
    assert!(has_warning(&imported, "1 table not imported"), "{:?}", imported.warnings);
    assert!(texts.contains(&"cell".to_string()), "table text is kept as paragraphs");
}

#[test]
fn word_screenplay_styles_map_to_script_elements() {
    let styles = r#"
<w:style w:type="paragraph" w:styleId="SH"><w:name w:val="Scene Heading"/></w:style>
<w:style w:type="paragraph" w:styleId="CH"><w:name w:val="Character"/></w:style>
<w:style w:type="paragraph" w:styleId="DL"><w:name w:val="Dialogue"/></w:style>"#;
    let body = [
        p(Some("SH"), &r("INT. ROOM - DAY")),
        p(Some("CH"), &r("MARA")),
        p(Some("DL"), &r("Hello.")),
        p(None, &r("EXT. YARD - NIGHT")),
    ]
    .concat();
    let imported = import(
        ImportFormat::Docx,
        &docx(Some(styles), None, &body),
        &ImportOptions { medium: Some(Medium::Screenplay), ..opts() },
    )
    .unwrap();
    assert_eq!(styles_of(&imported), ["scene-heading", "character", "dialogue", "scene-heading"]);
}

#[test]
fn word_refuses_a_part_that_inflates_beyond_the_limit() {
    // A zip bomb in miniature: a few KB on disk, more than the cap once
    // unpacked. It must be refused, not read into memory.
    let padding = "x".repeat(64 * 1024 * 1024 + 1);
    let bomb = docx(None, None, &format!("<w:p><w:r><w:t>{padding}</w:t></w:r></w:p>"));
    assert!(bomb.len() < 1024 * 1024, "the fixture really is small: {} bytes", bomb.len());
    let error = import(ImportFormat::Docx, &bomb, &opts()).unwrap_err();
    assert!(error.contains("refusing to read"), "{error}");
}

#[test]
fn word_rejects_files_that_are_not_documents() {
    assert!(import(ImportFormat::Docx, b"definitely not a zip", &opts()).is_err());
    let empty = docx(None, None, "");
    assert!(import(ImportFormat::Docx, &empty, &opts()).is_err());
}

// ---------------------------------------------------------------------------
// Round trips through our own exporters
// ---------------------------------------------------------------------------

mod round_trip {
    use super::*;
    use portmanteau_core::{sample, CompileType, ExportKind};

    fn exported(kind: ExportKind, compile: Option<CompileType>, tag: &str) -> Vec<u8> {
        let project = sample::demo();
        let mut settings = project.settings_for(kind);
        settings.compile_type = compile;
        let dir = std::env::temp_dir().join(format!("portmanteau-import-{}-{tag}", std::process::id()));
        let info = portmanteau_export::export(&project, &settings, Some(&dir.join(format!("out.{}", kind.extension()))))
            .expect("export");
        let bytes = std::fs::read(&info.path).expect("read export");
        let _ = std::fs::remove_dir_all(&dir);
        bytes
    }

    /// What kinds of element the demo's TV script holds, from the project itself.
    fn demo_script_kinds() -> Vec<String> {
        let project = sample::demo();
        let doc = project
            .documents
            .iter()
            .find(|d| d.title.starts_with("Cold Harbor"))
            .expect("demo script");
        doc.content.paragraphs.iter().map(|p| p.style_id.clone()).collect()
    }

    #[test]
    fn a_fountain_export_imports_back_to_the_same_elements() {
        let bytes = exported(ExportKind::Fountain, Some(CompileType::TvScript), "fountain");
        let imported = import(ImportFormat::Fountain, &bytes, &opts()).unwrap();
        let expected = demo_script_kinds();
        // Every scene document, in order; the act line a `#` section adds is not
        // something the writer typed.
        let mut got: Vec<String> = imported.documents.iter().flat_map(|d| d.content.paragraphs.iter().map(|p| p.style_id.clone())).collect();
        got.retain(|kind| kind != "act");
        // The export writes a title page and nothing the writer did not type.
        assert_eq!(got, expected, "element kinds survive Fountain");
        assert_eq!(imported.title.as_deref(), Some("The Salt Road"));
    }

    #[test]
    fn an_fdx_export_imports_back_to_the_same_elements() {
        let bytes = exported(ExportKind::Fdx, Some(CompileType::TvScript), "fdx");
        let imported = import(ImportFormat::Fdx, &bytes, &opts()).unwrap();
        assert_eq!(styles_of(&imported), demo_script_kinds());
        assert!(imported.warnings.is_empty(), "{:?}", imported.warnings);
    }

    #[test]
    fn a_docx_export_splits_back_into_its_chapters() {
        let bytes = exported(ExportKind::Docx, Some(CompileType::Prose), "docx");
        let imported = import(ImportFormat::Docx, &bytes, &opts()).unwrap();
        let titles: Vec<&str> = imported
            .documents
            .iter()
            .map(|d| d.title.as_str())
            .filter(|t| !t.is_empty())
            .collect();
        for expected in ["Chapter 1", "Chapter 2", "Chapter 3"] {
            assert!(titles.contains(&expected), "{expected} missing from {titles:?}");
        }
        assert_eq!(imported.title.as_deref(), Some("The Salt Road"));
        // Every paragraph of chapter one's text came back.
        let all: String = imported
            .documents
            .iter()
            .flat_map(|d| d.content.paragraphs.iter().map(text_of))
            .collect::<Vec<_>>()
            .join(" ");
        assert!(all.contains("The tide went out that morning"));
    }

    #[test]
    fn a_plain_text_export_imports_back_as_chapters() {
        let bytes = exported(ExportKind::Txt, Some(CompileType::Prose), "txt");
        let imported = import(ImportFormat::PlainText, &bytes, &opts()).unwrap();
        assert!(imported.paragraph_count() > 10);
        let all: String = imported
            .documents
            .iter()
            .flat_map(|d| d.content.paragraphs.iter().map(text_of))
            .collect::<Vec<_>>()
            .join(" ");
        assert!(all.contains("The tide went out that morning"));
    }
}

// ---------------------------------------------------------------------------
// Style mapping
// ---------------------------------------------------------------------------

fn with_map(pairs: &[(&str, &str)]) -> ImportOptions {
    ImportOptions {
        style_map: pairs.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(),
        ..ImportOptions::default()
    }
}

#[test]
fn target_tokens_round_trip() {
    for target in [
        Target::Heading(2),
        Target::Title,
        Target::Style("dialogue".into()),
        Target::Auto,
        Target::Skip,
    ] {
        assert_eq!(Target::parse(&target.token()), Some(target));
    }
    assert_eq!(Target::parse("nonsense"), None);
    assert_eq!(Target::parse("style:"), None);
    assert_eq!(Target::parse("heading:x"), None);
}

#[test]
fn word_reports_its_styles_and_the_writer_can_remap_them() {
    let body = [
        p(Some("Titulo1"), &r("Chapter One")),
        p(None, &r("First.")),
        p(Some("Quote"), &r("A quoted line.")),
        p(Some("Quote"), &r("Another.")),
        p(Some("Titulo1"), &r("Chapter Two")),
        p(None, &r("Second.")),
    ]
    .concat();
    let styles = format!(
        "{STYLES}{}",
        r#"<w:style w:type="paragraph" w:styleId="Quote"><w:name w:val="Quote"/></w:style>"#
    );
    let bytes = docx(Some(&styles), None, &body);

    // Defaults: headings split, everything else is body text.
    let plain = import(ImportFormat::Docx, &bytes, &opts()).unwrap();
    let find = |imported: &Imported, name: &str| imported.styles.iter().find(|s| s.name == name).cloned();
    let heading = find(&plain, "heading 1").expect("heading style listed");
    assert_eq!((heading.count, heading.target.clone()), (2, Target::Heading(1)));
    let quote = find(&plain, "Quote").expect("quote style listed");
    assert_eq!((quote.count, quote.default.clone(), quote.target.clone()), (2, Target::Style("body".into()), Target::Style("body".into())));
    assert_eq!(plain.documents.len(), 2);

    // Remap Quote to its own style and skip nothing else.
    let mapped = import(ImportFormat::Docx, &bytes, &with_map(&[("quote", "style:block-quote")])).unwrap();
    let all: Vec<_> = mapped.documents[0].content.paragraphs.iter().map(|p| p.style_id.as_str()).collect();
    assert_eq!(all, ["body", "block-quote", "block-quote"]);
    assert_eq!(find(&mapped, "Quote").unwrap().target, Target::Style("block-quote".into()));
    assert_eq!(find(&mapped, "Quote").unwrap().default, Target::Style("body".into()), "the default is still reported");

    // Skip drops the paragraphs; turning "Normal" into a heading changes the split.
    let skipped = import(ImportFormat::Docx, &bytes, &with_map(&[("Quote", "skip")])).unwrap();
    assert_eq!(skipped.documents[0].content.paragraphs.len(), 1);
    let resplit = import(ImportFormat::Docx, &bytes, &with_map(&[("heading 1", "style:body")])).unwrap();
    assert_eq!(resplit.documents.len(), 1, "no headings left to cut at");
}

#[test]
fn final_draft_paragraph_types_can_be_remapped_or_skipped() {
    let imported = import(ImportFormat::Fdx, FDX.as_bytes(), &opts()).unwrap();
    let names: Vec<_> = imported.styles.iter().map(|s| s.name.as_str()).collect();
    assert!(names.contains(&"Scene Heading") && names.contains(&"Dialogue"), "{names:?}");

    let mapped = import(
        ImportFormat::Fdx,
        FDX.as_bytes(),
        &with_map(&[("Dialogue", "style:action"), ("Character", "skip")]),
    )
    .unwrap();
    let doc = &mapped.documents[0].content.paragraphs;
    assert!(!doc.iter().any(|p| p.style_id == "character"), "character cues skipped");
    assert!(!doc.iter().any(|p| p.style_id == "dialogue"), "dialogue remapped");
    assert_eq!(doc.len(), 6);
    // A heading target means nothing inside a screenplay: the type keeps its own style.
    let kept = import(ImportFormat::Fdx, FDX.as_bytes(), &with_map(&[("Dialogue", "heading:1")])).unwrap();
    assert!(kept.documents[0].content.paragraphs.iter().any(|p| p.style_id == "dialogue"));
}

#[test]
fn fountain_and_plain_text_report_no_styles() {
    assert!(fountain("INT. ROOM - DAY\n\nSomeone speaks.\n").styles.is_empty());
    let text = import(ImportFormat::PlainText, b"One.\n\nTwo.", &opts()).unwrap();
    assert!(text.styles.is_empty());
}

#[test]
fn a_final_heading_with_no_body_still_makes_a_document() {
    let text = import(
        ImportFormat::PlainText,
        b"Chapter 1\n\nSome text here.\n\nChapter 2\n",
        &opts(),
    )
    .unwrap();
    assert_eq!(text.documents.len(), 2);
    assert_eq!(text.documents[1].title, "Chapter 2");

    let fountain_doc = fountain("# One\n\nINT. A - DAY\n\n# Two\n");
    assert_eq!(fountain_doc.documents.len(), 2);
    assert_eq!(fountain_doc.documents[1].title, "Two");
}

mod markdown_tests {
    use crate::{import, ImportFormat, ImportOptions};
    use portmanteau_core::{InlineContent, InlineMark};

    fn read(text: &str) -> crate::Imported {
        import(ImportFormat::Markdown, text.as_bytes(), &ImportOptions::default()).expect("markdown")
    }

    #[test]
    fn headings_split_chapters_and_emphasis_and_links_are_carried() {
        let imported = read("# The Tide\n\nMara *looked* at the **chart** and [the map](https://example.org/map?a=1).\nIt was wrong.\n\n# Low Water\n\nSecond.");
        assert_eq!(imported.documents.len(), 2);
        assert_eq!(imported.documents[0].title, "The Tide");
        assert_eq!(imported.documents[1].title, "Low Water");
        let paragraph = &imported.documents[0].content.paragraphs[0];
        assert_eq!(imported.documents[0].content.plain_text(), "Mara looked at the chart and the map. It was wrong.");
        let runs: Vec<_> = paragraph.content.iter().filter_map(|c| match c { InlineContent::Text(r) => Some(r), _ => None }).collect();
        assert!(runs.iter().any(|r| r.text == "looked" && r.marks.contains(&InlineMark::Italic)));
        assert!(runs.iter().any(|r| r.text == "chart" && r.marks.contains(&InlineMark::Bold)));
        assert!(runs.iter().any(|r| r.text == "the map" && r.link.as_deref() == Some("https://example.org/map?a=1")));
    }

    #[test]
    fn level_two_headings_split_when_there_is_no_level_one_and_deeper_ones_stay_as_bold_text() {
        let imported = read("## Part\n\ntext\n\n### Sub\n\nmore");
        assert_eq!(imported.documents.len(), 1);
        assert_eq!(imported.documents[0].title, "Part");
        assert_eq!(imported.documents[0].content.paragraphs.len(), 3);
        let sub = &imported.documents[0].content.paragraphs[1];
        assert!(matches!(&sub.content[0], InlineContent::Text(r) if r.text == "Sub" && r.marks.contains(&InlineMark::Bold)));
    }

    #[test]
    fn front_matter_names_the_work_and_unsafe_links_print_as_text() {
        let imported = read("---\ntitle: \"Salt\"\nauthor: Ada\n---\n\nSee [click](javascript:alert(1)) and ![a picture](x.png).");
        assert_eq!(imported.title.as_deref(), Some("Salt"));
        assert_eq!(imported.author.as_deref(), Some("Ada"));
        let text = imported.documents[0].content.plain_text();
        assert!(text.contains("click") && !text.contains("javascript"), "{text}");
        let runs: Vec<_> = imported.documents[0].content.paragraphs[0].content.iter().collect();
        assert!(runs.iter().all(|c| !matches!(c, InlineContent::Text(r) if r.link.is_some())));
        assert!(imported.warnings.iter().any(|w| w.contains("picture")), "{:?}", imported.warnings);
    }

    #[test]
    fn lists_rules_and_hard_breaks_keep_their_text() {
        let imported = read("- one\n- two\n\n1. first\n\n---\n\nline one  \nline two");
        let paragraphs = &imported.documents[0].content.paragraphs;
        let texts: Vec<String> = paragraphs.iter().map(|p| p.editor_text()).collect();
        assert_eq!(texts[0], "• one");
        assert_eq!(texts[1], "• two");
        assert_eq!(texts[2], "1. first");
        assert_eq!(texts[3], "* * *");
        assert!(paragraphs[4].content.iter().any(|c| matches!(c, InlineContent::HardBreak)));
    }

    #[test]
    fn hostile_markdown_is_read_quickly_and_without_deep_recursion() {
        let started = std::time::Instant::now();
        // Brackets nested far deeper than any link, and a long line of unmatched ones.
        let nested = format!("{}x{}", "[".repeat(50_000), "](u)".repeat(50_000));
        let unmatched = "[a".repeat(100_000);
        let imported = read(&format!("{nested}\n\n{unmatched}\n\n[[[[[[[[x](http://a.b)](http://c.d)](http://e.f)](http://g.h)](http://i.j)"));
        assert_eq!(imported.documents.len(), 1);
        assert!(started.elapsed() < std::time::Duration::from_secs(5), "took {:?}", started.elapsed());
    }

    #[test]
    fn the_extension_picks_the_markdown_reader() {
        assert_eq!(crate::detect(Some(std::path::Path::new("book.md")), b"# x"), Some(ImportFormat::Markdown));
        assert_eq!(crate::detect(Some(std::path::Path::new("book.txt")), b"x"), Some(ImportFormat::PlainText));
    }
}

mod word_links_and_pictures {
    use super::*;
    use std::io::Write;

    fn docx_with(body: &str, rels: &str, media: &[(&str, &[u8])]) -> Vec<u8> {
        let mut buffer = Vec::new();
        {
            let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut buffer));
            let options = zip::write::SimpleFileOptions::default();
            zip.start_file("word/document.xml", options).unwrap();
            zip.write_all(format!(
                r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><w:body>{body}</w:body></w:document>"#
            ).as_bytes()).unwrap();
            zip.start_file("word/_rels/document.xml.rels", options).unwrap();
            zip.write_all(format!(r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{rels}</Relationships>"#).as_bytes()).unwrap();
            for (name, bytes) in media {
                zip.start_file(*name, options).unwrap();
                zip.write_all(bytes).unwrap();
            }
            zip.finish().unwrap();
        }
        buffer
    }

    const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3, 4];

    fn drawing(rid: &str) -> String {
        format!(r#"<w:r><w:drawing><wp:inline><wp:extent cx="2540000" cy="1270000"/><wp:docPr id="1" name="p" descr="A chart"/><a:graphic><a:graphicData><pic:pic xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:blipFill><a:blip r:embed="{rid}"/></pic:blipFill></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#)
    }

    #[test]
    fn web_hyperlinks_become_links_and_other_targets_are_plain_text() {
        let bytes = docx_with(
            r#"<w:p><w:r><w:t xml:space="preserve">See </w:t></w:r><w:hyperlink r:id="rId1"><w:r><w:t>the chart</w:t></w:r></w:hyperlink><w:r><w:t xml:space="preserve"> and </w:t></w:r><w:hyperlink r:id="rId2"><w:r><w:t>a file</w:t></w:r></w:hyperlink></w:p>"#,
            r#"<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="https://example.org/chart?a=1" TargetMode="External"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="file:///etc/passwd" TargetMode="External"/>"#,
            &[],
        );
        let imported = import(ImportFormat::Docx, &bytes, &opts()).expect("docx");
        let runs: Vec<_> = imported.documents[0].content.paragraphs[0].content.iter().filter_map(|c| match c { InlineContent::Text(r) => Some(r), _ => None }).collect();
        assert_eq!(runs.iter().find(|r| r.text == "the chart").unwrap().link.as_deref(), Some("https://example.org/chart?a=1"));
        assert!(runs.iter().find(|r| r.text == "a file").unwrap().link.is_none(), "a file: link is never carried");
        assert!(runs.iter().find(|r| r.text == "See ").unwrap().link.is_none());
    }

    #[test]
    fn embedded_pictures_are_carried_on_paragraphs_of_their_own() {
        let body = format!(r#"<w:p>{}<w:r><w:t>Caption text</w:t></w:r></w:p><w:p>{}</w:p>"#, drawing("rId7"), drawing("rId7"));
        let bytes = docx_with(
            &body,
            r#"<Relationship Id="rId7" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/image1.png"/>"#,
            &[("word/media/image1.png", PNG)],
        );
        let imported = import(ImportFormat::Docx, &bytes, &opts()).expect("docx");
        assert_eq!(imported.images.len(), 1, "the same picture twice is stored once");
        assert!(imported.images[0].name.ends_with(".png") && imported.images[0].bytes == PNG);
        let paragraphs = &imported.documents[0].content.paragraphs;
        assert_eq!(paragraphs.len(), 3, "picture, text, picture");
        let first = match &paragraphs[0].content[0] { InlineContent::Image(i) => i, other => panic!("{other:?}") };
        assert_eq!(first.asset_id, format!("images/{}", imported.images[0].name));
        assert_eq!(first.alt_text, "A chart");
        assert_eq!((first.width, first.height), (Some(200.0), Some(100.0)), "2 in by 1 in, from EMU");
        assert_eq!(text_of(&paragraphs[1]), "Caption text");
        assert!(imported.warnings.iter().all(|w| !w.contains("image")), "{:?}", imported.warnings);
    }

    #[test]
    fn pictures_of_other_types_or_paths_that_climb_out_are_not_carried() {
        let body = format!(r#"<w:p><w:r><w:t>Text</w:t></w:r>{}</w:p><w:p>{}</w:p>"#, drawing("rId1"), drawing("rId2"));
        let bytes = docx_with(
            &body,
            r#"<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/image1.emf"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="../../etc/passwd"/>"#,
            &[("word/media/image1.emf", b"not a png")],
        );
        let imported = import(ImportFormat::Docx, &bytes, &opts()).expect("docx");
        assert!(imported.images.is_empty());
        assert!(imported.warnings.iter().any(|w| w.contains("2 images not imported")), "{:?}", imported.warnings);
    }
}

mod dual_dialogue_import {
    use super::*;
    use portmanteau_core::rich_text::DUAL_CHARACTER_STYLE;

    #[test]
    fn fountain_caret_cues_become_dual_cues_and_the_warning_is_gone() {
        let imported = import(
            ImportFormat::Fountain,
            b"INT. ROOM - DAY\n\nMARA\nNow.\n\nJOSEPH ^\nNever.\n",
            &opts(),
        )
        .expect("fountain");
        let styles: Vec<&str> = imported.documents[0].content.paragraphs.iter().map(|p| p.style_id.as_str()).collect();
        assert_eq!(styles, ["scene-heading", "character", "dialogue", DUAL_CHARACTER_STYLE, "dialogue"]);
        assert_eq!(text_of(&imported.documents[0].content.paragraphs[3]), "JOSEPH");
        assert!(imported.warnings.iter().all(|w| !w.contains("Dual")), "{:?}", imported.warnings);
    }

    #[test]
    fn final_draft_dual_dialogue_marks_the_second_speaker() {
        let fdx = r#"<?xml version="1.0"?><FinalDraft DocumentType="Script"><Content>
<Paragraph Type="Scene Heading"><Text>INT. ROOM - DAY</Text></Paragraph>
<Paragraph><DualDialogue>
<Paragraph Type="Character"><Text>MARA</Text></Paragraph><Paragraph Type="Dialogue"><Text>Now.</Text></Paragraph>
<Paragraph Type="Character"><Text>JOSEPH</Text></Paragraph><Paragraph Type="Dialogue"><Text>Never.</Text></Paragraph>
</DualDialogue></Paragraph></Content></FinalDraft>"#;
        let imported = import(ImportFormat::Fdx, fdx.as_bytes(), &opts()).expect("fdx");
        let styles: Vec<&str> = imported.documents[0].content.paragraphs.iter().map(|p| p.style_id.as_str()).collect();
        assert_eq!(styles, ["scene-heading", "character", "dialogue", DUAL_CHARACTER_STYLE, "dialogue"]);
    }
}

mod footnote_import {
    use super::*;
    use std::io::Write;
    use portmanteau_core::InlineContent;

    fn notes_of(imported: &crate::Imported) -> Vec<String> {
        imported.documents[0]
            .content
            .paragraphs
            .iter()
            .flat_map(|p| p.content.iter())
            .filter_map(|c| match c {
                InlineContent::Note(n) => Some(n.text()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn markdown_footnote_references_become_notes() {
        let imported = import(
            ImportFormat::Markdown,
            b"The wall[^a] stood, and so did the light[^2].[^zz]\n\n[^a]: Built in 1790.\n[^2]: The lamp room.\n",
            &opts(),
        )
        .expect("markdown");
        assert_eq!(notes_of(&imported), vec!["Built in 1790.", "The lamp room."]);
        assert_eq!(imported.documents[0].content.plain_text(), "The wall stood, and so did the light.", "the markers are not text");
        assert!(imported.warnings.iter().any(|w| w.contains("1 footnote not imported")), "an undefined reference is reported: {:?}", imported.warnings);
        // The definitions are not left behind as paragraphs.
        assert_eq!(imported.documents[0].content.paragraphs.len(), 1);
    }

    #[test]
    fn word_footnotes_and_endnotes_become_notes_in_place() {
        let mut buffer = Vec::new();
        {
            let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut buffer));
            let options = zip::write::SimpleFileOptions::default();
            zip.start_file("word/document.xml", options).unwrap();
            zip.write_all(br#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>The wall</w:t></w:r><w:r><w:footnoteReference w:id="2"/></w:r><w:r><w:t xml:space="preserve"> stood.</w:t></w:r><w:r><w:endnoteReference w:id="3"/></w:r></w:p></w:body></w:document>"#).unwrap();
            zip.start_file("word/footnotes.xml", options).unwrap();
            zip.write_all(br#"<?xml version="1.0"?><w:footnotes xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:footnote w:type="separator" w:id="-1"><w:p><w:r><w:separator/></w:r></w:p></w:footnote><w:footnote w:id="2"><w:p><w:r><w:footnoteRef/></w:r><w:r><w:t xml:space="preserve"> Built in 1790.</w:t></w:r></w:p></w:footnote></w:footnotes>"#).unwrap();
            zip.start_file("word/endnotes.xml", options).unwrap();
            zip.write_all(br#"<?xml version="1.0"?><w:endnotes xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:endnote w:id="3"><w:p><w:r><w:t>See the appendix.</w:t></w:r></w:p></w:endnote></w:endnotes>"#).unwrap();
            zip.finish().unwrap();
        }
        let imported = import(ImportFormat::Docx, &buffer, &opts()).expect("docx");
        assert_eq!(notes_of(&imported), vec!["Built in 1790.", "See the appendix."]);
        assert_eq!(imported.documents[0].content.plain_text(), "The wall stood.");
        assert!(imported.warnings.iter().all(|w| !w.contains("footnote")), "{:?}", imported.warnings);
    }
}

mod note_amplification {
    use super::*;

    #[test]
    fn a_note_referenced_many_times_is_copied_once_and_long_notes_are_capped() {
        let long = "x".repeat(100_000);
        // Many paragraphs, each referring to the same note many times.
        let paragraph = "w[^a] ".repeat(500);
        let refs = vec![paragraph; 10].join("\n\n");
        let source = format!("{refs}\n\n[^a]: {long}\n");
        let imported = import(ImportFormat::Markdown, source.as_bytes(), &opts()).expect("markdown");
        let notes: Vec<_> = imported.documents[0]
            .content
            .paragraphs
            .iter()
            .flat_map(|p| p.content.iter())
            .filter_map(|c| match c {
                portmanteau_core::InlineContent::Note(n) => Some(n.text()),
                _ => None,
            })
            .collect();
        assert_eq!(notes.len(), 1, "one copy, not five thousand");
        assert!(notes[0].chars().count() <= 20_000);
        assert!(imported.warnings.iter().any(|w| w.contains("footnote")), "{:?}", imported.warnings);
    }
}

mod scene_splitting {
    use super::*;

    const SCRIPT: &str = "FADE IN:\n\nINT. HARBOR - DAWN\n\nMara walks the wall.\n\nMARA\nWe missed the tide.\n\nCUT TO:\n\nEXT. PIER - DAY\n\nShe waits.\n\nSMASH CUT TO:\n\nShe is gone.\n\nINT. LAMP ROOM - NIGHT\n\nThe lamp turns.\n";

    fn kinds(doc: &crate::ImportedDocument) -> Vec<String> {
        doc.content.paragraphs.iter().map(|p| p.style_id.clone()).collect()
    }

    #[test]
    fn a_fountain_script_becomes_one_document_per_scene_titled_by_its_heading() {
        let imported = import(ImportFormat::Fountain, SCRIPT.as_bytes(), &opts()).expect("fountain");
        let titles: Vec<&str> = imported.documents.iter().map(|d| d.title.as_str()).collect();
        // The "SMASH CUT TO:" ends the pier scene, so what follows it (no heading) starts a scene of its own.
        assert_eq!(titles, ["INT. HARBOR - DAWN", "EXT. PIER - DAY", "", "INT. LAMP ROOM - NIGHT"]);
        // FADE IN: stays with the first scene; a closing transition stays with its scene.
        assert_eq!(kinds(&imported.documents[0])[0], "transition");
        assert_eq!(kinds(&imported.documents[0]).last().unwrap(), "transition");
        assert_eq!(text_of(&imported.documents[0].content.paragraphs[0]), "FADE IN:");
        assert_eq!(kinds(&imported.documents[2]), ["action"]);
        assert!(imported.documents.iter().all(|d| d.kind == portmanteau_core::DocKind::Scene));
    }

    #[test]
    fn without_transitions_a_script_is_cut_at_each_scene_heading() {
        let imported = import(
            ImportFormat::Fountain,
            b"INT. ROOM - DAY\n\nOne.\n\nEXT. STREET - DAY\n\nTwo.\n\nINT. CAFE - NIGHT\n\nThree.\n",
            &opts(),
        )
        .expect("fountain");
        assert_eq!(imported.documents.len(), 3);
        assert_eq!(imported.documents[2].title, "INT. CAFE - NIGHT");
    }

    #[test]
    fn sections_become_act_lines_on_their_first_scene_and_one_document_is_still_possible() {
        let source = "# ACT ONE\n\n= Mara arrives.\n\nINT. HARBOR - DAWN\n\nOne.\n\nEXT. PIER - DAY\n\nTwo.\n\n# ACT TWO\n\nINT. LAMP ROOM - NIGHT\n\nThree.\n";
        let imported = import(ImportFormat::Fountain, source.as_bytes(), &opts()).expect("fountain");
        let titles: Vec<&str> = imported.documents.iter().map(|d| d.title.as_str()).collect();
        assert_eq!(titles, ["INT. HARBOR - DAWN", "EXT. PIER - DAY", "INT. LAMP ROOM - NIGHT"]);
        assert_eq!(kinds(&imported.documents[0])[0], "act");
        assert_eq!(text_of(&imported.documents[0].content.paragraphs[0]), "ACT ONE");
        assert_eq!(imported.documents[0].synopsis, "Mara arrives.");
        assert_eq!(kinds(&imported.documents[2])[0], "act");
        // The writer can still ask for one document.
        let whole = import(
            ImportFormat::Fountain,
            SCRIPT.as_bytes(),
            &ImportOptions { split: Split::Never, ..opts() },
        )
        .expect("fountain");
        assert_eq!(whole.documents.len(), 1);
    }

    #[test]
    fn prose_is_not_cut_by_scene_rules() {
        let imported = import(ImportFormat::PlainText, b"INT. ROOM - DAY\n\nOne.\n\nEXT. STREET - DAY\n\nTwo.\n", &opts()).expect("text");
        assert_eq!(imported.documents.len(), 1);
    }
}
