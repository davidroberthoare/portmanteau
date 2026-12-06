import { useEffect, useMemo, useState } from "react";
import { api } from "../api";
import { tr } from "../i18n";
import { useUi } from "../state/ui";
import css from "./views.module.css";

interface Entry { name: string; description: string; example: string }

/** The command desk: every command the core offers, with a JSON payload box, "Fill example" and the raw reply. */
export function CommandDesk() {
  const say = useUi((s) => s.say);
  const [commands, setCommands] = useState<Entry[]>([]);
  const [query, setQuery] = useState("");
  const [name, setName] = useState("");
  const [payload, setPayload] = useState("{}");
  const [reply, setReply] = useState("");
  const [busy, setBusy] = useState(false);
  useEffect(() => void api.commandList().then(setCommands, (e: Error) => say(e.message, true)), []); // eslint-disable-line react-hooks/exhaustive-deps
  const shown = useMemo(() => {
    const q = query.trim().toLowerCase();
    return q ? commands.filter((c) => c.name.toLowerCase().includes(q) || c.description.toLowerCase().includes(q)) : commands;
  }, [commands, query]);
  const chosen = commands.find((c) => c.name === name);
  const pick = (c: Entry) => { setName(c.name); setPayload(c.example || "{}"); };
  const run = async () => {
    let body: object;
    try {
      body = JSON.parse(payload || "{}") as object;
    } catch (e) {
      setReply(`${tr("The payload is not valid JSON:")} ${(e as Error).message}`);
      return;
    }
    setBusy(true);
    try {
      setReply(JSON.stringify(await api.raw(name, body), null, 2));
    } catch (e) {
      setReply(String(e));
    } finally {
      setBusy(false);
    }
  };
  return (
    <section className={css.page}>
      <div className={css.head}>
        <h1>{tr("Command desk")}</h1>
        <p>{tr("Every action in Portmanteau is a command. Pick one, edit its JSON and run it. Changes are real.")}</p>
      </div>
      <div className={css.split}>
        <div style={{ width: 280, flex: "none" }}>
          <input type="search" value={query} placeholder={tr("Search commands")} aria-label={tr("Search commands")} onChange={(e) => setQuery(e.target.value)} style={{ width: "100%", boxSizing: "border-box", padding: 5, marginBottom: 6 }} />
          <ul className={css.list} style={{ maxHeight: "60vh", overflow: "auto" }}>
            {shown.map((c) => (
              <li key={c.name}>
                <button type="button" aria-current={c.name === name} onClick={() => pick(c)} style={{ background: c.name === name ? "var(--accent-soft)" : undefined }}>
                  <strong>{c.name}</strong>
                  <span>{c.description}</span>
                </button>
              </li>
            ))}
          </ul>
        </div>
        <div style={{ flex: 1, minWidth: 0, display: "flex", flexDirection: "column", gap: 8 }}>
          <label className={css.formRow}>
            <span>{tr("Command")}</span>
            <input value={name} onChange={(e) => setName(e.target.value)} aria-label={tr("Command")} placeholder="document.list" />
          </label>
          <textarea value={payload} onChange={(e) => setPayload(e.target.value)} aria-label={tr("Payload")} spellCheck={false} rows={8} style={{ fontFamily: "var(--font-mono, monospace)", padding: 8, border: "1px solid var(--border)", borderRadius: "var(--radius)", background: "var(--raised)", color: "var(--text)" }} />
          <div className={css.tools} style={{ marginLeft: 0 }}>
            <button type="button" disabled={!chosen} onClick={() => chosen && setPayload(chosen.example || "{}")}>{tr("Fill example")}</button>
            <button type="button" className={css.primary} disabled={!name || busy} onClick={() => void run()}>{tr("Run")}</button>
            <button type="button" onClick={() => setReply("")}>{tr("Clear")}</button>
          </div>
          <pre aria-label={tr("Reply")} style={{ margin: 0, padding: 8, minHeight: 160, maxHeight: "40vh", overflow: "auto", background: "var(--paper)", color: "var(--paper-text)", border: "1px solid var(--border)", borderRadius: "var(--radius)", whiteSpace: "pre-wrap", wordBreak: "break-word" }}>{reply || tr("The reply appears here.")}</pre>
        </div>
      </div>
    </section>
  );
}
