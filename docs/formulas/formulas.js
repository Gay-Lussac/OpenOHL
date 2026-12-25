// This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
// SPDX-License-Identifier: AGPL-3.0-or-later (GNU Affero General Public
// License v3.0 or later); see the LICENSE file or https://www.gnu.org/licenses/.

// Sets the manual's formulas with the copy of KaTeX beside this file. A page
// without a formula loads nothing more. tools/mdbook_formulas.py wrote each
// one, as it stands in the source, into <span class="formula">.
(() => {
  "use strict";
  const beside = new URL(".", document.currentScript.src);
  const formulas = document.querySelectorAll(".formula");
  if (formulas.length === 0) return;
  for (const file of ["katex/katex.min.css", "formulas.css"]) {
    const link = document.createElement("link");
    link.rel = "stylesheet";
    link.href = new URL(file, beside);
    document.head.append(link);
  }
  const script = document.createElement("script");
  script.src = new URL("katex/katex.min.js", beside);
  script.onload = () => {
    for (const f of formulas) {
      const text = f.textContent;
      window.katex.render(text.slice(2, -2), f, {
        displayMode: text.startsWith("\\["),
        throwOnError: false,
        strict: false,
      });
    }
  };
  document.head.append(script);
})();
