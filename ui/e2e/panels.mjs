// A helper of the e2e checks (T-124): show the tab of a panel in its stack of the layout host. In the default layout
// (design note 4.1) the building and the list of floors share one stack, so a check that clicks a storey or types a
// path shows the tab first, as a person does.
export async function showPanel(page, panel) {
    await page.evaluate((p) => {
        const tab = document.querySelector(`[data-testid="stack-tab"][data-panel="${p}"]`);
        if (tab && tab.getAttribute("aria-selected") !== "true") tab.click();
    }, panel);
    await page.waitForFunction((p) => !document.querySelector(`[data-leaf="${p}"]`)?.classList.contains("hidden"), panel);
}
