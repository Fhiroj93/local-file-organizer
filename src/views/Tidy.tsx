import { useCallback, useEffect, useMemo, useState } from "react";
import { api, type Move, type Outcome, type Plan } from "../api";
import type { ViewProps } from "../App";
import { base, count, parent, sep, size } from "../util";

export default function Tidy({ folder, settings, save, run, busy, say }: ViewProps) {
  const [plan, setPlan] = useState<Plan | null>(null);
  const [skip, setSkip] = useState<Set<string>>(new Set());
  const [done, setDone] = useState<Outcome | null>(null);
  const [folders, setFolders] = useState<string[]>([]);

  const load = useCallback((s = settings) => run("Looking through the folder…", async () => { setPlan(await api.preview(folder, s)); setSkip(new Set()); }), [folder, settings, run]);
  useEffect(() => { load(); api.folders().then(setFolders); }, []); // eslint-disable-line react-hooks/exhaustive-deps

  const groups = useMemo(() => { const m = new Map<string, Move[]>(); for (const mv of plan?.moves ?? []) m.set(mv.folder, [...(m.get(mv.folder) ?? []), mv]); return [...m].sort((a, b) => a[0].localeCompare(b[0])); }, [plan]);
  const chosen = plan?.moves.filter((m) => !skip.has(m.from)) ?? [];
  const set = (paths: string[], on: boolean) => setSkip((s) => { const n = new Set(s); paths.forEach((p) => (on ? n.delete(p) : n.add(p))); return n; });
  const option = async (patch: Partial<typeof settings>) => { const s = { ...settings, ...patch }; await run("Saving…", () => save(s)); load(s); };
  const resend = (m: Move, to: string) => plan && setPlan({ ...plan, moves: plan.moves.map((x) => { if (x.from !== m.from) return x; const s = sep(plan.root); return { ...x, folder: to, reason: "Chosen by you", to: [plan.root, ...to.split("/"), base(x.to)].join(s) }; }) });

  if (done) return (
    <div className="done">
      <h1>{count(done.moved, "file")} moved</h1>
      {done.failed.length > 0 && <><p>{count(done.failed.length, "file")} stayed where they were, usually because another program has them open.</p><ul className="plain">{done.failed.slice(0, 20).map((f) => <li key={f.path}><strong>{base(f.path)}</strong> {f.error}</li>)}</ul></>}
      <div className="acts"><button className="primary" disabled={!!busy} onClick={() => { setDone(null); load(); }}>Look again</button><button disabled={!!busy} onClick={() => run("Putting files back…", async () => { const r = await api.undo(done.runId); setDone(null); setPlan(await api.preview(folder, settings)); say(`${count(r.moved, "file")} put back.`); })}>Undo this clean-up</button></div>
    </div>
  );

  return (
    <>
      <div className="options">
        <label><input type="checkbox" checked={settings.includeSubfolders} disabled={!!busy} onChange={(e) => option({ includeSubfolders: e.target.checked })} />Include subfolders</label>
        <label><input type="checkbox" checked={settings.groupByYear} disabled={!!busy} onChange={(e) => option({ groupByYear: e.target.checked })} />Add a folder for each year</label>
        <button className="text" disabled={!!busy} onClick={() => load()}>Scan again</button>
      </div>
      {plan && !plan.moves.length && !busy && <div className="empty"><h1>Nothing to tidy here</h1><p>{plan.unchanged ? `${count(plan.unchanged, "file")} left alone: already sorted, an unknown type, or covered by one of your rules.` : "This folder has no loose files."}</p></div>}
      {groups.map(([name, moves]) => {
        const on = moves.filter((m) => !skip.has(m.from)).length;
        return (
          <details className="folder" key={name} open={groups.length <= 12 || undefined}>
            <summary><input type="checkbox" aria-label={`Move files into ${name}`} checked={on > 0} ref={(el) => { if (el) el.indeterminate = on > 0 && on < moves.length; }} onClick={(e) => e.stopPropagation()} onChange={() => set(moves.map((m) => m.from), on === 0)} /><span className="fname">{name}</span><span className="meta">{count(moves.length, "file")}, {size(moves.reduce((n, m) => n + m.size, 0))}</span></summary>
            <ul>{moves.slice(0, 300).map((m) => (
              <li key={m.from}>
                <label><input type="checkbox" checked={!skip.has(m.from)} onChange={(e) => set([m.from], e.target.checked)} /><span><b>{base(m.from)}</b>{plan && parent(m.from, plan.root) && <small>from {parent(m.from, plan.root)}</small>}{base(m.to) !== base(m.from) && <small>will be named {base(m.to)}</small>}</span></label>
                <span className="why">{m.reason}</span>
                <select aria-label={`Folder for ${base(m.from)}`} value={m.folder} onChange={(e) => resend(m, e.target.value)}>{[...new Set([m.folder, ...folders])].map((f) => <option key={f}>{f}</option>)}</select>
                <span className="size">{size(m.size)}</span>
              </li>))}
              {moves.length > 300 && <li className="more">and {moves.length - 300} more</li>}
            </ul>
          </details>);
      })}
      {plan && plan.moves.length > 0 && (
        <div className="bar"><p><strong>{count(chosen.length, "file")}</strong> into {count(new Set(chosen.map((m) => m.folder)).size, "folder")}. Nothing is deleted or replaced, and you can undo it.</p>
          <button className="primary" disabled={!chosen.length || !!busy} onClick={() => run("Moving files…", async () => setDone(await api.apply(plan.root, chosen)))}>Move {count(chosen.length, "file")}</button></div>)}
    </>
  );
}
