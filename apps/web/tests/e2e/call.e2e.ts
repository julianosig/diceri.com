import { readFile } from 'node:fs/promises';
import { openMyRoom, signUp } from './support/accounts.ts';
import { expect, test, type Browser, type Page } from '@playwright/test';

/**
 * Signs the page up (rooms need an account) and skips when the API has no media
 * server configured (no DICERI_LIVEKIT_*). Returns the username.
 */
async function skipWithoutMedia(page: Page): Promise<string> {
	const username = await signUp(page);
	const room = (await (await page.request.post('/api/v1/rooms', { data: {} })).json()) as {
		code: string;
		hostKey: string;
	};
	const session = await page.request.post(`/api/v1/rooms/${room.code}/host-session`, {
		headers: { 'x-diceri-key': room.hostKey },
		data: { name: 'Probe', outputLanguage: 'en' }
	});
	test.skip(session.status() === 503, 'LiveKit is not configured (set DICERI_LIVEKIT_* in .env)');
	return username;
}

/** The host opens their room and joins; returns the room's address for guests. */
async function hostJoins(page: Page): Promise<string> {
	const room = await openMyRoom(page);
	await page.getByLabel('Your name').fill('Host');
	await page.getByRole('button', { name: 'Join now' }).click();
	await expect(page.getByRole('button', { name: 'Leave call' })).toBeVisible({ timeout: 20_000 });
	return room;
}

async function guestAsks(browser: Browser, url: string): Promise<Page> {
	const context = await browser.newContext({ permissions: ['microphone'] });
	const guest = await context.newPage();
	// No account: guests join as they are (ADR 0019).
	await guest.goto(url);
	await guest.getByLabel('Your name').fill('Guest');
	await guest.getByRole('button', { name: 'Ask to join' }).click();
	await expect(guest.getByRole('heading', { name: 'Asking to be let in…' })).toBeVisible();
	return guest;
}

test('host admits a guest and both are in the call', async ({ page, browser }) => {
	await skipWithoutMedia(page);
	const guest = await guestAsks(browser, await hostJoins(page));

	await expect(page.getByText('Guest wants to join this call')).toBeVisible({ timeout: 10_000 });
	await page.getByRole('button', { name: 'Admit' }).click();

	await expect(guest.getByRole('button', { name: 'Leave call' })).toBeVisible({ timeout: 20_000 });
	await expect(page.getByRole('article', { name: 'Guest' })).toBeVisible({ timeout: 20_000 });
	await expect(guest.getByRole('article', { name: 'Host' })).toBeVisible();

	await page.getByRole('button', { name: 'Audio settings' }).click();
	const receiving = page
		.getByRole('row', { name: /Receiving/ })
		.getByRole('cell')
		.first();
	await expect
		.poll(async () => Number.parseInt((await receiving.textContent()) ?? '0', 10), {
			timeout: 20_000
		})
		.toBeGreaterThan(0);
});

test('a guest who reloads comes straight back, without being let in again', async ({
	page,
	browser
}) => {
	await skipWithoutMedia(page);
	const guest = await guestAsks(browser, await hostJoins(page));
	await page.getByRole('button', { name: 'Admit' }).click();
	await expect(guest.getByRole('button', { name: 'Leave call' })).toBeVisible({ timeout: 20_000 });

	await guest.reload();
	await expect(guest.getByRole('button', { name: 'Leave call' })).toBeVisible({ timeout: 20_000 });
	await expect(page.getByRole('button', { name: 'Admit' })).toHaveCount(0);
});

test('host denies a guest', async ({ page, browser }) => {
	await skipWithoutMedia(page);
	const guest = await guestAsks(browser, await hostJoins(page));

	await page.getByRole('button', { name: 'Deny' }).click();
	await expect(guest.getByRole('heading', { name: "You can't join this meeting" })).toBeVisible({
		timeout: 10_000
	});
});

test('host can hear themselves through the server', async ({ page }) => {
	await skipWithoutMedia(page);
	await hostJoins(page);
	await page.getByRole('button', { name: 'Audio settings' }).click();
	await page.getByRole('radio', { name: 'Via server' }).click();
	await expect(page.getByRole('radio', { name: 'Via server' })).toHaveAttribute(
		'aria-checked',
		'true'
	);
});

test('anyone can walk into an open room at /@username', async ({ page, browser }) => {
	const owner = await skipWithoutMedia(page);
	await openMyRoom(page);
	// The host picks who gets in on the pre-join screen; the live room updates at once.
	await Promise.all([
		page.waitForResponse((r) => r.url().endsWith('/api/v1/rooms') && r.ok()),
		page.getByText('Anyone can join').click()
	]);
	await page.getByLabel('Your name').fill('Host');
	await page.getByRole('button', { name: 'Join now' }).click();
	await expect(page.getByRole('button', { name: 'Leave call' })).toBeVisible({ timeout: 20_000 });

	const visitor = await (await browser.newContext({ permissions: ['microphone'] })).newPage();
	await visitor.goto(`/@${owner}`);
	// No account needed: the visitor goes straight to pre-join as a guest (ADR 0019).
	await expect(visitor.getByRole('button', { name: 'Join now' })).toBeVisible();
	await visitor.getByLabel('Your name').fill('Walk-in');
	await visitor.getByRole('button', { name: 'Join now' }).click();
	await expect(visitor.getByRole('button', { name: 'Leave call' })).toBeVisible({
		timeout: 20_000
	});
	await expect(page.getByRole('article', { name: 'Walk-in' })).toBeVisible({ timeout: 20_000 });
});

test('people see each other on camera, and turning it off shows the avatar', async ({
	page,
	browser
}) => {
	await skipWithoutMedia(page);
	const room = await openMyRoom(page);
	// Pre-join previews the (fake) camera, on by default.
	await expect(page.getByRole('region', { name: 'Camera' }).locator('video')).toBeVisible();
	await page.getByLabel('Your name').fill('Host');
	await page.getByRole('button', { name: 'Join now' }).click();
	await expect(page.getByRole('button', { name: 'Leave call' })).toBeVisible({ timeout: 20_000 });

	const guest = await guestAsks(browser, room);
	await page.getByRole('button', { name: 'Admit' }).click();
	const hostTile = guest.getByRole('article', { name: 'Host' });
	await expect(hostTile.locator('video')).toBeVisible({ timeout: 20_000 });

	await page.getByRole('button', { name: 'Turn camera off' }).click();
	await expect(hostTile.locator('video')).toBeHidden({ timeout: 10_000 });
});

test('reloading mid-call goes straight back into the call at the room address', async ({
	page
}) => {
	const username = await skipWithoutMedia(page);
	await hostJoins(page);
	// In the call, the address is the room's, not /open.
	await expect(page).toHaveURL(new RegExp(`/@${username}$`));
	await expect(page.getByRole('timer')).toBeVisible();

	await page.reload();
	await expect(page.getByRole('button', { name: 'Leave call' })).toBeVisible({ timeout: 20_000 });
});

test('the host records the call as their tab shows it, saved as a video', async ({ page }) => {
	await skipWithoutMedia(page);
	await hostJoins(page);
	// The browser asks to share this tab; the test browser accepts on its own.
	await page.getByRole('button', { name: 'Record call' }).click();
	const stop = page.getByRole('button', { name: 'Stop recording and save the video' });
	await expect(stop).toHaveText('0:02', { timeout: 10_000 });

	const [download] = await Promise.all([page.waitForEvent('download'), stop.click()]);
	expect(download.suggestedFilename()).toMatch(
		/^diceri-\d{4}-\d{2}-\d{2}-\d{2}-\d{2}\.(mp4|webm)$/
	);
	const size = (await readFile(await download.path())).byteLength;
	expect(size).toBeGreaterThan(10_000);
	await expect(page.getByRole('button', { name: 'Record call' })).toBeVisible();
});
