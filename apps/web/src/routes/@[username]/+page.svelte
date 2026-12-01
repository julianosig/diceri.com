<script lang="ts">
	import { refreshAll } from '$app/navigation';
	import { page } from '$app/state';
	import { SiteHeader } from '#lib/features/landing/index.ts';
	import { MeetingFlow } from '#lib/features/meeting/index.ts';
	import { RoomOffline } from '#lib/features/room/index.ts';
	import { startGuestVisit } from '#lib/features/account/index.ts';
	import { i18n } from '#lib/i18n/index.ts';
	import { Button } from '#lib/components/ui/index.ts';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
	/**
	 * A room counts as live for visitors only while someone is in its call: an opened room
	 * nobody joined (or everyone left) shows as not live instead of a door nobody answers.
	 */
	const open = $derived(data.room !== null && data.room.people !== 0);
	const mascot = $derived(data.room?.mascot ?? data.profile?.mascot ?? null);

	/** A visitor without an account gets a guest visit (ADR 0019) once the room shows. */
	let visit = $state<'none' | 'starting' | 'ready' | 'failed'>('none');
	const ready = $derived(!data.visitor || visit === 'ready');
	$effect(() => {
		if (!open || !data.visitor || visit !== 'none') return;
		visit = 'starting';
		startGuestVisit()
			.then(() => (visit = 'ready'))
			.catch(() => (visit = 'failed'));
	});

	/** How often a visitor at a claimed, not-live room looks again. */
	const RECHECK_MS = 4000;

	// A claimed room that is not live yet keeps checking, so visitors move on to join (or
	// ask to) as soon as the host starts the call, without pressing Try again. The media
	// server also needs a second or two to report someone who just joined.
	$effect(() => {
		if (open || mascot === null) return;
		const timer = setInterval(() => {
			void refreshAll();
		}, RECHECK_MS);
		return () => {
			clearInterval(timer);
		};
	});
</script>

<svelte:head>
	<title>@{data.username} · Diceri</title>
</svelte:head>

{#if data.room && open && visit === 'failed'}
	<SiteHeader />
	<main class="flex justify-center px-4 pt-6 pb-16">
		<div class="flex flex-col items-center gap-3">
			<p role="alert" class="text-red-600">{i18n.t.onboarding.failed}</p>
			<Button variant="secondary" onclick={() => (visit = 'none')}>
				{i18n.t.roomOffline.tryAgain}
			</Button>
		</div>
	</main>
{:else if data.room && open && !ready}
	<SiteHeader />
{:else if data.room && open}
	{#key data.room.code}
		<MeetingFlow
			room={data.room}
			hostKey={undefined}
			meetingUrl={page.url.href}
			visitor={data.visitor}
			guest={data.guest}
		>
			{#snippet header()}<SiteHeader />{/snippet}
		</MeetingFlow>
	{/key}
{:else}
	<SiteHeader />
	<main class="flex justify-center px-4 pt-6 pb-16">
		<RoomOffline username={data.username} {mascot} onretry={() => refreshAll()} />
	</main>
{/if}
