//! Comments in a Word export: the writer's comments and their replies, on the same
//! words, so an editor can answer them in Word. Prose only.

use portmanteau_core::Project;

use crate::util::xml_escape;

/// Left in the body where a commented run starts and ends. Text is escaped, so it
/// cannot contain these.
pub(crate) fn start_mark(id: &str) -> String {
    format!("<!--cs:{id}-->")
}

pub(crate) fn end_mark(id: &str) -> String {
    format!("<!--ce:{id}-->")
}

/// The package parts for comments: `comments.xml` and `commentsExtended.xml`.
pub(crate) struct CommentParts {
    pub(crate) comments: String,
    pub(crate) extended: String,
}

fn stamp(created: &str) -> String {
    match (created.get(..10), created.get(11..16)) {
        (Some(day), Some(time)) => format!(" w:date=\"{}T{}:00Z\"", xml_escape(day), xml_escape(time)),
        _ => String::new(),
    }
}

/// Turns the marks in `body` into Word's comment ranges, keeping only the first start
/// and the last end of each, and removing any other mark.
pub(crate) fn place(project: &Project, body: &mut String, include: bool) -> Option<CommentParts> {
    let mut entries = String::new();
    let mut extended = String::new();
    let mut next = 0u32;
    let author = Some(project.author.trim()).filter(|a| !a.is_empty()).unwrap_or("Author");
    for comment in include.then_some(&project.documents).into_iter().flatten().flat_map(|d| &d.comments) {
        let (start, end) = (start_mark(&comment.id), end_mark(&comment.id));
        let (Some(at), Some(to)) = (body.find(&start), body.rfind(&end)) else { continue };
        let thread = std::iter::once((&comment.author, &comment.created, &comment.text))
            .chain(comment.replies.iter().map(|r| (&r.author, &r.created, &r.text)));
        let (mut starts, mut ends) = (String::new(), String::new());
        let mut parent = String::new();
        for (who, created, text) in thread {
            let id = next;
            next += 1;
            // Word wants a hexadecimal paragraph id below 0x80000000.
            let para = format!("{:08X}", 0x1000_0000 + id);
            let who = if who.is_empty() { author } else { who };
            let mut paragraphs = String::new();
            let lines: Vec<&str> = text.split('\n').collect();
            for (n, line) in lines.iter().enumerate() {
                let last = if n + 1 == lines.len() { format!(" w14:paraId=\"{para}\"") } else { String::new() };
                paragraphs.push_str(&format!("<w:p{last}><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>", xml_escape(line)));
            }
            let initials: String = who.split_whitespace().filter_map(|w| w.chars().next()).take(3).collect();
            entries.push_str(&format!(
                "<w:comment w:id=\"{id}\" w:author=\"{}\" w:initials=\"{}\"{}>{paragraphs}</w:comment>",
                xml_escape(who),
                xml_escape(&initials),
                stamp(created)
            ));
            let answers = if parent.is_empty() { String::new() } else { format!(" w15:paraIdParent=\"{parent}\"") };
            extended.push_str(&format!("<w15:commentEx w15:paraId=\"{para}\"{answers} w15:done=\"{}\"/>", u8::from(comment.resolved)));
            if parent.is_empty() {
                parent = para;
            }
            starts.push_str(&format!("<w:commentRangeStart w:id=\"{id}\"/>"));
            ends.push_str(&format!("<w:commentRangeEnd w:id=\"{id}\"/><w:r><w:commentReference w:id=\"{id}\"/></w:r>"));
        }
        // The later one first, so the earlier position still holds.
        body.replace_range(to..to + end.len(), &ends);
        body.replace_range(at..at + start.len(), &starts);
    }
    while let Some(at) = body.find("<!--c") {
        let Some(length) = body[at..].find("-->") else { break };
        body.replace_range(at..at + length + 3, "");
    }
    (next > 0).then(|| CommentParts {
        comments: format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:comments xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:w14=\"http://schemas.microsoft.com/office/word/2010/wordml\" xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\" mc:Ignorable=\"w14\">{entries}</w:comments>"
        ),
        extended: format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w15:commentsEx xmlns:w15=\"http://schemas.microsoft.com/office/word/2012/wordml\">{extended}</w15:commentsEx>"
        ),
    })
}
