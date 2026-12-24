import { tr } from "../i18n";

/** What to call a version with no name of its own. */
export const snapshotName = (name: string, auto: boolean) => name || (auto ? tr("Automatic snapshot") : tr("Snapshot"));
export const checkpointName = (label: string) => label || tr("Automatic checkpoint");
