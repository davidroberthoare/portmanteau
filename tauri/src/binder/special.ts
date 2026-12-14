import { tr } from "../i18n";

export interface SpecialPage { front: boolean; title: string; text: string }

/** The special pages of a book that the Compile screen and the style sheets know about, as skeletons to fill in. */
export function specialPages(): SpecialPage[] {
  return [
    { front: true, title: tr("Title page"), text: tr("[Title]\n[Subtitle]\nby [Author name]") },
    { front: true, title: tr("Half title"), text: tr("[Title]") },
    { front: true, title: tr("Copyright"), text: tr("Copyright © [Year] [Author name]\nAll rights reserved. No part of this book may be reproduced in any form without written permission from the copyright holder, except for brief quotations in a review.\n[Publisher name]\n[Publisher address or website]\nFirst edition: [Month Year]\nISBN: [ISBN]\nCover design: [Name]") },
    { front: true, title: tr("Dedication"), text: tr("For [name]") },
    { front: true, title: tr("Epigraph"), text: tr("[A quotation]\n— [Source]") },
    { front: true, title: tr("Table of contents"), text: tr("The table of contents is built when you compile. Switch it on in Compile; this page marks where it belongs.") },
    { front: true, title: tr("Foreword"), text: tr("[Foreword]") },
    { front: true, title: tr("Preface"), text: tr("[Preface]") },
    { front: false, title: tr("Afterword"), text: tr("[Afterword]") },
    { front: false, title: tr("Acknowledgements"), text: tr("With thanks to [names].") },
    { front: false, title: tr("About the author"), text: tr("[Author name] is [a short biography].") },
    { front: false, title: tr("Author's note"), text: tr("[Author's note]") },
    { front: false, title: tr("Glossary"), text: tr("[Term] — [meaning]") },
    { front: false, title: tr("Also by the author"), text: tr("[Titles]") },
    { front: false, title: tr("Publishing details"), text: tr("Set in [typeface].\nPublished by [Publisher name], [place].\nPrinted in [country].") },
  ];
}

/** Which matter folder (Front or Back) a row is in or is, climbing to the top; null elsewhere. */
export function matterRoot(rows: { id: string; parent: string | null; title: string; kind: string }[], id: string): { id: string; front: boolean } | null {
  let at = rows.find((r) => r.id === id);
  while (at?.parent) at = rows.find((r) => r.id === at!.parent);
  if (!at || at.kind !== "Folder") return null;
  if (at.title === "Front Matter") return { id: at.id, front: true };
  if (at.title === "Back Matter") return { id: at.id, front: false };
  return null;
}
