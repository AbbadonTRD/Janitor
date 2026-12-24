import { expect, test, type Page } from '@playwright/test';
import { answerWith, given, open } from './helpers';
import { sampleDevice } from './samples';

const right = (page: Page) => page.getByRole('complementary');
const main = (page: Page) => page.getByRole('main');
const entry = (page: Page) => page.getByRole('navigation').getByRole('button', { name: 'Treiber prüfen' });

test('what is known shows at once, the vendors are asked in the background', async ({ page }) => {
  const known = sampleDevice('Card', { state: 'notChecked', checked: null });
  await open(page, { devices: [known], stuck: ['checkDevices'] });
  expect(await given(page, 'devices')).toHaveLength(0);
  await entry(page).click();
  await expect(right(page)).toContainText('Noch nicht geprüft.');
  await expect(main(page)).toContainText('Das dauert rund eine halbe Minute.');
  expect(await given(page, 'checkDevices')).toEqual([false]);
  await expect(main(page).getByRole('button', { name: 'Nochmals suchen' })).toBeDisabled();
});

test('a new driver, and the vendor opens', async ({ page }) => {
  await open(page, { devices: [sampleDevice('Card', { state: 'notChecked' })], checkedDevices: [sampleDevice('Card', { state: 'new', latest: '26.1' })] });
  await entry(page).click();
  await expect(right(page).getByRole('heading')).toHaveText('Card');
  await expect(main(page)).toContainText('1 neuer Treiber.');
  await expect(right(page)).toContainText('AMD hat die neuere Version 26.1.');
  await expect(main(page)).toContainText('Geprüft am 24.12.2026 um 09:10');
  await expect(entry(page)).toContainText('1');
  await expect(right(page)).toContainText('Janitor installiert selbst keine Treiber.');
  await right(page).getByRole('button', { name: 'AMD für Card öffnen' }).click();
  expect(await given(page, 'openDevice')).toEqual(['adrenalin']);
  await main(page).getByRole('button', { name: 'Nochmals suchen' }).click();
  expect(await given(page, 'checkDevices')).toEqual([false, true]);
});

for (const state of ['couldNotCheck', 'askVendor', 'notChecked'] as const)
  test(`never sounds up to date: ${state}`, async ({ page }) => {
    await open(page, { devices: [sampleDevice('Card'), sampleDevice('Other', { state })] });
    await entry(page).click();
    await expect(main(page)).toContainText('Nicht alles ist geprüft.');
    await main(page).locator('.entry').nth(1).click();
    await expect(main(page).locator('.entry').nth(1)).toContainText('Unklar');
    await expect(right(page).getByRole('heading')).toHaveText('Other');
    await expect(right(page)).not.toContainText(/neueste Version|aktuell/i);
  });

test('a card that was taken out is no open question', async ({ page }) => {
  await open(page, { devices: [sampleDevice('Card'), sampleDevice('Old', { state: 'notFound' })] });
  await entry(page).click();
  await expect(main(page)).toContainText('Nichts Neueres gefunden.');
  await expect(main(page).locator('.entry').nth(1)).not.toContainText(/neueste|aktuell/i);
});

test('failures are said', async ({ page }) => {
  await open(page, { fail: { devices: 'broken' } });
  await entry(page).click();
  await expect(main(page)).toContainText('Die Treiber liessen sich nicht lesen.');
  await answerWith(page, { fail: { checkDevices: 'broken' }, devices: [sampleDevice('Card')] });
  await main(page).getByRole('button', { name: 'Nochmals versuchen' }).click();
  await expect(right(page).getByRole('alert')).toHaveText('Das Prüfen hat nicht geklappt.');
  await expect(main(page).locator('.entry')).toHaveCount(1);
});
