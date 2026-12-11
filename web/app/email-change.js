// The email-change step of the account page. One code waits at a time. The page
// renders from `pending`; this module owns the rules: what a reload restores, which
// server answers end the wait, and that Cancel reaches the server.
//
// The app hands in its API call, so this module is tested with a fake in
// web/app/test/email-change.mjs, with no browser.

// Server answers after which the waiting code can no longer be confirmed, so the
// page goes back to the request step. A wrong code is not in this list: the person
// can correct it and try again.
const ENDED_CODES = ["EMAIL_CODE_EXPIRED", "EMAIL_NO_PENDING", "EMAIL_TAKEN"];

/**
 * @param {object} deps
 * @param {(path: string, options?: object) => Promise<any>} deps.api the app's API call.
 *   It rejects with an Error whose `code` is the server's error code.
 */
export function createEmailChange({ api }) {
  let pending = null;

  return {
    /** The waiting change, `{ newEmail, expiresInSeconds }`, or null. */
    get pending() {
      return pending;
    },

    /** Restores a waiting change after sign-in or a reload. */
    async load() {
      const status = await api("/api/v1/auth/email/change");
      pending = status?.pending
        ? { newEmail: status.new_email, expiresInSeconds: status.expires_in_seconds }
        : null;
      return pending;
    },

    /**
     * Asks for a code. The server gives the same answer whether or not the address
     * already has an account, so the page cannot say whether a code really went out.
     * `totp` is sent only for an account with two-factor sign-in.
     */
    async request({ newEmail, password, totp }) {
      const body = { new_email: newEmail, current_password: password };
      if (totp !== undefined) body.totp_code = totp;
      const answer = await api("/api/v1/auth/email/change", { method: "POST", body });
      pending = {
        newEmail,
        expiresInSeconds: answer?.expires_in_seconds ?? 15 * 60,
      };
      return pending;
    },

    /** Applies the change with the code. A code the server has ended clears the step. */
    async confirm(code) {
      try {
        const user = await api("/api/v1/auth/email/confirm", { method: "POST", body: { code } });
        pending = null;
        return user;
      } catch (error) {
        if (ENDED_CODES.includes(error.code)) pending = null;
        throw error;
      }
    },

    /** Cancels the waiting change on the server. If the cancel fails, the step stays. */
    async cancel() {
      if (pending) await api("/api/v1/auth/email/change", { method: "DELETE" });
      pending = null;
    },

    /** Drops the local copy at sign-out. The server keeps its record until the code ends. */
    forget() {
      pending = null;
    },
  };
}
