import { tr } from "../i18n";
import { useHelp, type HelpTopic } from "../state/help";
import { Dialog } from "./Dialog";
import css from "./Shell.module.css";

/** The guide's words. Built in, so it reads the same offline; for readers as much as writers. */
function topics(): { id: HelpTopic; title: string; text: string[] }[] {
  return [
    { id: "start", title: tr("The short version"), text: [
      tr("You send someone a copy. They read it, comment or edit, and send it back. You decide what goes into your book. Your own project is never changed until you say so."),
      tr("Nobody types in the same document at the same time, so there is nothing to collide with."),
    ] },
    { id: "send", title: tr("Sharing your work"), text: [
      tr("Choose File › Share with someone… and type their name."),
      tr("Read and comment: they can select words and leave a note, but cannot change your text. Edit: they can change it, and you choose which changes to keep."),
      tr("If they may edit, you can send just the text of some chapters, or the whole project with your notes, research and characters."),
      tr("Then send it as a file (attach it to an email, say) or as a link."),
    ] },
    { id: "reader", title: tr("If someone sent you a copy"), text: [
      tr("A link opens by itself in your web browser. A file is opened in Portmanteau with File › Open project zip…."),
      tr("To comment, select some words and choose Comment. If you were asked to edit, just type."),
      tr("When you are done, choose Send comments back or Send changes back. If you got a file, save the one it makes and email it to the writer."),
      tr("In a copy for commenting, Finished commenting takes you back to your own work."),
    ] },
    { id: "back", title: tr("Getting it back"), text: [
      tr("For a file, choose File › Open what someone sent back…. For a link, choose File › Shared links…."),
      tr("Comments appear on the words they were about. Changes are shown with yours and theirs side by side: tick the ones you want."),
      tr("If you both changed the same paragraph, you pick one of the two. A checkpoint is saved first, so you can always go back."),
    ] },
    { id: "rounds", title: tr("Comments, back and forth"), text: [
      tr("Reply to a comment, then share with the same name again: their earlier comments and your replies go with the new copy."),
      tr("Nobody sees another reader's comments. Your own comments stay with you unless you tick Include my own comments, or share the whole project."),
      tr("Resolving is yours to do: if a reader resolves a comment, it stays open on your side."),
    ] },
    { id: "links", title: tr("Links: new versions and who is where"), text: [
      tr("Anyone who has a link can open that copy, so send it privately. It stops working after the time you chose, or when you choose Stop sharing."),
      tr("Open what they sent before you send the latest version. They receive it as a fresh copy."),
      tr("With an editing link, you each see which chapter the other is working on."),
      tr("Replies can only be collected on the computer that made the link."),
    ] },
    { id: "word", title: tr("Working with Word"), text: [
      tr("In Compile, choose Word and tick Comments, for an editor to answer in Word."),
      tr("Bring their file back with File › Open what someone sent back…. Only comments come back, not changes to the text."),
    ] },
    { id: "server", title: tr("Setting up links"), text: [
      tr("Files need no setup. Links need a small folder on a web host you control, with PHP 8 and https. It is set up once, and someone comfortable with web hosting can do it in a few minutes."),
      tr("That person builds the folder with scripts/build-share-server.sh, puts a long key in relay-config.php and uploads it. The steps are in docs/sharing-server.md, which comes with the program's source."),
      tr("Then enter the server's address and key in the Share window. Your readers need neither: they just click the link."),
    ] },
    { id: "privacy", title: tr("Privacy"), text: [
      tr("Nothing leaves your computer unless you share it. A file goes only where you send it."),
      tr("Copies sent by link are locked before they leave, and the server cannot read them. Whoever runs the server can still see their size and when they are fetched, and controls the web page your readers use, so choose a host you trust."),
    ] },
  ];
}

/** *Help › How sharing works*, and the link on every sharing window. */
export function SharingHelp() {
  const { topic, hide } = useHelp();
  if (!topic) return null;
  return (
    <Dialog title={tr("How sharing works")} onClose={hide}>
      <div className={css.guide}>
        {topics().map((t) => (
          <details key={t.id} open={t.id === topic} ref={(el) => { if (el && t.id === topic && topic !== "start") el.scrollIntoView({ block: "nearest" }); }}>
            <summary>{t.title}</summary>
            {t.text.map((p) => <p key={p}>{p}</p>)}
          </details>
        ))}
      </div>
      <div className={css.buttons}>
        <button type="button" onClick={hide}>{tr("Close")}</button>
      </div>
    </Dialog>
  );
}
