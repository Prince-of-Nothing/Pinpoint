// The state of the offline map banner, worked out from the installed packs. Kept free of
// the DOM so web/app/test/offline-banner.mjs can check it with no browser.
//
// The banner offers the download when no pack is installed or the list could not be read
// (the download may still work then). When the pack is installed it says so and offers
// removal, so the person can take the map back off the device.

export const DEFAULT_OFFLINE_STATUS = "Download the Moldova map to browse without a connection.";

const MOLDOVA_ID = "moldova";

/**
 * @param {Array<{id: string, name?: string}>} packs the installed packs, from listPacks()
 * @param {{listFailed?: boolean}} [options] true when the packs could not be listed
 * @returns {{installed: boolean, status: string, showDownload: boolean, showRemove: boolean}}
 */
export function offlineBannerState(packs, { listFailed = false } = {}) {
  const notInstalled = {
    installed: false,
    status: DEFAULT_OFFLINE_STATUS,
    showDownload: true,
    showRemove: false,
  };
  if (listFailed) return notInstalled;
  const pack = packs.find((entry) => entry.id === MOLDOVA_ID) || packs[0];
  if (!pack) return notInstalled;
  return {
    installed: true,
    status: `${pack.name || pack.id} is installed`,
    showDownload: false,
    showRemove: true,
  };
}
