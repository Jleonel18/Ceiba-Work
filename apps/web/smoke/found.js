// Founds one more organization as a person does, from their menu (E18-1),
// and answers its identifier and its team code. `page` is signed in.
async function foundFromMenu(page, base, name) {
  await page.goto(`${base}/projects`);
  await page.locator('.who').click();
  await page.getByRole('menuitem', { name: 'Crear una organización' }).click();
  await page.locator('dialog[open] #org-name').fill(name);
  await page.keyboard.press('Enter');
  await page.locator('.who .label', { hasText: name }).waitFor({ state: 'attached', timeout: 20000 });
  const { organizations } = await (await page.request.get(`${base}/api/v1/me`)).json();
  const { id } = organizations.find((one) => one.name === name);
  const { team_code } = await (await page.request.get(`${base}/api/v1/organizations/${id}/team-code`)).json();
  return { id, code: team_code };
}

module.exports = { foundFromMenu };
