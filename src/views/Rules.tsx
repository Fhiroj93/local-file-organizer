import { useEffect, useState } from "react";
import { api, type Rule } from "../api";
import type { ViewProps } from "../App";

const blank: Rule = { name: "", enabled: true, extensions: [], nameMatches: "", largerThanMb: null, olderThanDays: null, action: "move", destination: "", rename: "" };
const num = (v: string) => (v.trim() === "" || Number.isNaN(Number(v)) ? null : Number(v));

function describe(r: Rule) {
  const c = [r.extensions.length && `type is ${r.extensions.join(" or ")}`, r.nameMatches && `name matches "${r.nameMatches}"`, r.largerThanMb != null && `larger than ${r.largerThanMb} MB`, r.olderThanDays != null && `older than ${r.olderThanDays} days`].filter(Boolean);
  return `${c.length ? "When " + c.join(" and ") : "No conditions, so it does nothing"}: ${r.action === "leave" ? "leave it alone" : `move to ${r.destination || "its usual folder"}${r.rename ? ` as "${r.rename}"` : ""}`}`;
}

export default function Rules({ settings, save, run, busy, say }: ViewProps) {
  const [edit, setEdit] = useState<{ at: number; rule: Rule; ext: string } | null>(null);
  const [folders, setFolders] = useState<string[]>([]);
  useEffect(() => { api.folders().then(setFolders); }, []);
  const store = (rules: Rule[], msg: string) => run("Saving…", async () => { await save({ ...settings, rules }); say(msg); });
  const swap = (i: number, j: number) => { const r = [...settings.rules]; [r[i], r[j]] = [r[j], r[i]]; store(r, "Order changed."); };
  const patch = (p: Partial<Rule>) => edit && setEdit({ ...edit, rule: { ...edit.rule, ...p } });

  if (edit) {
    const r = edit.rule, ext = edit.ext.split(/[\s,]+/).map((x) => x.replace(/^\./, "").toLowerCase()).filter(Boolean);
    const empty = !ext.length && !r.nameMatches.trim() && r.largerThanMb == null && r.olderThanDays == null;
    return (
      <form className="form" onSubmit={async (e) => { e.preventDefault(); const rules = [...settings.rules]; rules[edit.at] = { ...r, name: r.name.trim() || "Untitled rule", extensions: ext }; await store(rules, "Rule saved."); setEdit(null); }}>
        <h1>{edit.at < settings.rules.length ? "Edit rule" : "New rule"}</h1>
        <label>Name<input value={r.name} onChange={(e) => patch({ name: e.target.value })} placeholder="Client contracts" autoFocus /></label>
        <fieldset><legend>When all of these are true</legend>
          <label>File types<input value={edit.ext} onChange={(e) => setEdit({ ...edit, ext: e.target.value })} placeholder="pdf, docx" /></label>
          <label>Name contains<input value={r.nameMatches} onChange={(e) => patch({ nameMatches: e.target.value })} placeholder="contract, or report-*-final" /></label>
          <label>Larger than (MB)<input inputMode="decimal" defaultValue={r.largerThanMb ?? ""} onChange={(e) => patch({ largerThanMb: num(e.target.value) })} /></label>
          <label>Older than (days)<input inputMode="numeric" defaultValue={r.olderThanDays ?? ""} onChange={(e) => { const n = num(e.target.value); patch({ olderThanDays: n === null ? null : Math.round(n) }); }} /></label>
        </fieldset>
        <fieldset><legend>Then</legend>
          <label>Action<select value={r.action} onChange={(e) => patch({ action: e.target.value as Rule["action"] })}><option value="move">Move it</option><option value="leave">Leave it where it is</option></select></label>
          {r.action === "move" && <><label>To folder<input value={r.destination} onChange={(e) => patch({ destination: e.target.value })} placeholder="Work/Contracts/{year}" /></label><label>Rename to<input value={r.rename} onChange={(e) => patch({ rename: e.target.value })} placeholder="{date} {name}" /></label>
            <p className="hint">You can use {"{name} {date} {year} {month} {day} {ext} {category}"}. Leave the new name empty to keep the old one.</p></>}
        </fieldset>
        {empty && <p className="hint">Fill in at least one condition.</p>}
        <div className="acts"><button className="primary" disabled={empty || !!busy}>Save rule</button><button type="button" onClick={() => setEdit(null)}>Cancel</button></div>
      </form>
    );
  }
  return (
    <>
      <div className="head"><div><h1>Your rules</h1><p>Checked from top to bottom before the built-in folders. The first match wins.</p></div><button className="primary" onClick={() => setEdit({ at: settings.rules.length, rule: blank, ext: "" })}>Add rule</button></div>
      <ol className="rules">{settings.rules.map((r, i) => (
        <li key={i} className={r.enabled ? "" : "off"}><label className="switch dark"><input type="checkbox" role="switch" aria-label={`Use ${r.name}`} checked={r.enabled} onChange={(e) => store(settings.rules.map((x, j) => (j === i ? { ...x, enabled: e.target.checked } : x)), e.target.checked ? "Rule on." : "Rule off.")} /><span aria-hidden="true" /></label>
          <div><b>{r.name}</b><small>{describe(r)}</small></div>
          <div className="acts"><button className="text" disabled={i === 0} onClick={() => swap(i, i - 1)}>Up</button><button className="text" disabled={i === settings.rules.length - 1} onClick={() => swap(i, i + 1)}>Down</button><button className="text" onClick={() => setEdit({ at: i, rule: r, ext: r.extensions.join(", ") })}>Edit</button><button className="text" onClick={() => store(settings.rules.filter((_, j) => j !== i), "Rule removed.")}>Remove</button></div></li>))}</ol>
      {!settings.rules.length && <p className="hint">No rules yet. For example, send every PDF with &ldquo;contract&rdquo; in its name to Work/Contracts.</p>}
      <h2>Built-in folders</h2><p>Switch off any folder you don&rsquo;t want. Those files stay where they are.</p>
      <div className="chips">{folders.map((f) => <label key={f}><input type="checkbox" checked={!settings.skipCategories.includes(f)} onChange={(e) => run("Saving…", () => save({ ...settings, skipCategories: e.target.checked ? settings.skipCategories.filter((x) => x !== f) : [...settings.skipCategories, f] }))} />{f}</label>)}</div>
      <h2>Keep tidy</h2><label className="inline">Wait until a new file is <input type="number" min={1} max={10080} value={settings.minAgeMinutes} onChange={(e) => { const n = Math.round(Number(e.target.value)); if (n >= 1) save({ ...settings, minAgeMinutes: n }); }} /> minutes old before moving it</label>
    </>
  );
}
