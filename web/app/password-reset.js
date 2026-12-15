// Password reset by emailed code, for an email account that has forgotten its password.
// The sign-in page shows one step at a time: the address, then the code, the new password
// and, when two-factor is on, the authenticator code. This module owns the two requests and
// what the page remembers between them. The app hands in its API call, so
// web/app/test/password-reset.mjs runs it with a fake and no browser.

/**
 * @param {object} deps
 * @param {(path: string, options?: object) => Promise<any>} deps.api the app's API call.
 *   It rejects with an Error whose `code` is the server's error code.
 */
export function createPasswordReset({ api }) {
  // The address the last code was requested for. It is kept while the code can be entered.
  let address = null;

  return {
    /** The address a code was requested for, or null when no code is being entered. */
    get address() {
      return address;
    },

    /**
     * Asks for a code. The server answers the same way whether or not the address belongs to
     * an account, so the page cannot say whether a code really went out.
     */
    async request(email) {
      await api("/api/v1/auth/password/reset/request", { method: "POST", body: { email } });
      address = email;
      return { expiresInSeconds: 15 * 60 };
    },

    /**
     * Sets the new password with the code. A wrong or expired code keeps the step, so the
     * person can correct it or ask for a new one. `totp` is sent only when one was typed.
     */
    async confirm({ code, newPassword, confirmPassword, totp }) {
      if (!address) throw new Error("Ask for a code first.");
      const body = {
        email: address,
        code,
        new_password: newPassword,
        confirm_password: confirmPassword,
      };
      if (totp) body.totp_code = totp;
      const answer = await api("/api/v1/auth/password/reset/confirm", { method: "POST", body });
      address = null;
      return answer;
    },

    /** Gives up the step, for example when the page goes back to sign-in. */
    forget() {
      address = null;
    },
  };
}
