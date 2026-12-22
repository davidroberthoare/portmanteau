import { tr, trf } from "../i18n";
import css from "./Shell.module.css";

/** Where a link upload has got to: below 0 while the copy is still being made. */
export function UploadProgress({ value }: { value: number }) {
  const label = value < 0 ? tr("Preparing the copy…") : trf("Uploading… {percent}%", { percent: Math.round(value * 100) });
  return (
    <div className={css.upload} role="status">
      <span>{label}</span>
      {value < 0 ? <progress aria-label={label} /> : <progress aria-label={label} max={1} value={value} />}
    </div>
  );
}
