// The checks the account-deletion form runs before it asks the server. Kept free of
// the DOM so web/app/test/account-delete.mjs can run it with no browser.
//
// An anonymous account has no password, so only an email account must type one. The
// server still decides whether the password is right.

/**
 * @param {object} input
 * @param {string} input.confirm the word typed in the confirmation box
 * @param {string} input.password the current password as typed ("" when empty)
 * @param {boolean} input.anonymous whether the account is anonymous
 * @returns {string | null} the message to show, or null when the form may ask the server
 */
export function deletionRefusal({ confirm, password, anonymous }) {
  if (confirm !== "DELETE") return "Type DELETE to confirm account deletion.";
  if (!anonymous && !password) return "Enter your current password to delete your account.";
  return null;
}
