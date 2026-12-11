// The recovery-code dialog shown once after an anonymous account is created.
//
// It is a blocking step: the person must tick "I saved it" before they can dismiss
// the dialog, because the code is the only way back into an anonymous account.
//
// The app hands in what it owns (the DOM lookup, the status line and the clipboard);
// this module owns the dialog, so it can be tested with fakes and no browser.

/**
 * @param {object} deps
 * @param {(id: string) => HTMLElement | null} deps.$ element lookup
 * @param {(el: HTMLElement, visible: boolean) => void} deps.show
 * @param {(text: string, isError?: boolean) => void} deps.setStatus the app's status line
 * @param {{writeText: (text: string) => Promise<void>} | undefined} [deps.clipboard]
 */
export function createRecoveryDialog({
  $,
  show,
  setStatus,
  clipboard = globalThis.navigator?.clipboard,
}) {
  /** Show the code and hold the dialog open until it is acknowledged. */
  function open(code) {
    $("recovery-code").textContent = code;
    $("recovery-ack").checked = false;
    $("recovery-dismiss").disabled = true;
    show($("recovery-panel"), true);
    $("recovery-copy").focus({ preventScroll: true });
  }

  /** Hide the dialog and forget the code; used on dismiss and on sign-out. */
  function close() {
    show($("recovery-panel"), false);
    $("recovery-code").textContent = "";
  }

  /** Wire the dialog's own controls. */
  function bind() {
    $("recovery-copy").addEventListener("click", async () => {
      const code = $("recovery-code").textContent;
      try {
        await clipboard.writeText(code);
        setStatus("Recovery code copied.");
      } catch (_) {
        setStatus("Select the code and copy it manually.", true);
      }
    });
    $("recovery-ack").addEventListener("change", () => {
      $("recovery-dismiss").disabled = !$("recovery-ack").checked;
    });
    $("recovery-dismiss").addEventListener("click", close);
  }

  return { open, close, bind };
}
