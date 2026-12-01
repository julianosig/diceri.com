<script lang="ts">
	import { i18n } from '#lib/i18n/index.ts';
	import { GuestOffer, startGuestVisit } from '#lib/features/account/index.ts';
	import { onMount, type Snippet } from 'svelte';
	import { resolve } from '$app/paths';
	import { House } from '@lucide/svelte';
	import { Button, buttonVariants } from '#lib/components/ui/index.ts';
	import { CallScreen, MeetingInfoCard, TimeLeft } from '#lib/features/call/index.ts';
	import { TranscriptView } from '#lib/features/translation/index.ts';
	import {
		JoinRequestList,
		JoinRequestToast,
		PreJoin,
		WaitingScreen,
		type JoinDevices,
		type Profile
	} from '#lib/features/lobby/index.ts';
	import type { Room } from '#lib/features/room/index.ts';
	import { MeetingFlow } from '../meeting-flow.svelte.ts';

	interface Props {
		room: Room;
		hostKey: string | undefined;
		meetingUrl: string;
		/** The site header, shown around the call (pre-join, waiting, end) but not in it. */
		header?: Snippet;
		/** Called once the call itself starts (after pre-join or waiting). */
		oncall?: () => void;
		/** Joining without a known account: a guest visit (ADR 0019) is renewed on rejoin. */
		visitor?: boolean;
		/** Known to be signed out: an account is offered after the call. */
		guest?: boolean;
	}

	let {
		room,
		hostKey,
		meetingUrl,
		header,
		oncall,
		visitor = false,
		guest = false
	}: Props = $props();

	let rejoinFailed = $state(false);
	/** While a guest declines the account, their visit is ending: rejoining waits. */
	let declining = $state(false);
	/** While rejoining renews the visit, declining waits. */
	let rejoining = $state(false);

	/** Back to pre-join; a visitor (who may have declined the account) renews the visit. */
	async function rejoin(): Promise<void> {
		rejoinFailed = false;
		rejoining = true;
		try {
			if (visitor) await startGuestVisit();
			flow.phase = 'prejoin';
		} catch {
			rejoinFailed = true;
		} finally {
			rejoining = false;
		}
	}
	// Every room API path uses the link code (never shown: it opens the room).
	// svelte-ignore state_referenced_locally
	const roomId = room.code;

	// One flow per page visit; the route remounts this component for another room.
	// svelte-ignore state_referenced_locally
	const flow = new MeetingFlow(roomId, hostKey, room.minutesLeft);
	$effect(() => {
		if (flow.phase === 'call') oncall?.();
	});
	let showInfo = $state(true);
	const requests = $derived(flow.hostRequests);

	onMount(() => {
		return () => {
			void flow.dispose();
		};
	});
</script>

{#if flow.phase === 'call' && flow.session}
	<CallScreen
		session={flow.session}
		peopleBadge={requests?.pending.length ?? 0}
		onleave={() => flow.leave()}
		onendforeveryone={flow.isHost ? () => flow.endForEveryone() : undefined}
	>
		{#snippet peopleExtra()}
			{#if requests}
				<JoinRequestList
					requests={requests.pending}
					ondecide={(id: string, admit: boolean) => requests.decide(id, admit)}
				/>
			{/if}
		{/snippet}
		{#snippet status()}
			{#if flow.deadline}<TimeLeft deadline={flow.deadline} />{/if}
		{/snippet}
		{#snippet overlay()}
			{#if requests?.toast}
				{@const request = requests.toast}
				<JoinRequestToast
					{request}
					ondecide={(admit: boolean) => requests.decide(request.id, admit)}
					ondismiss={() => {
						requests.dismiss(request.id);
					}}
				/>
			{/if}
			{#if flow.isHost && showInfo}
				<MeetingInfoCard url={meetingUrl} onclose={() => (showInfo = false)} />
			{/if}
		{/snippet}
	</CallScreen>
{:else}
	{@render header?.()}
	<main class={['flex flex-col items-center py-10', header ? 'pt-6' : 'min-h-dvh justify-center']}>
		{#if flow.phase === 'waiting'}
			<WaitingScreen
				status={flow.knock.status}
				error={flow.knock.error}
				oncancel={() => {
					flow.cancelKnock();
				}}
			/>
		{:else if flow.phase === 'left' || flow.phase === 'ended'}
			<section class="flex w-full flex-col items-center gap-6 px-4 text-center">
				<h1 class="text-3xl">
					{#if flow.movedElsewhere}{i18n.t.meeting
							.movedElsewhere}{:else if flow.lostConnection}{i18n.t.meeting
							.disconnected}{:else if flow.phase === 'left'}{i18n.t.meeting
							.left}{:else if flow.endedBy === 'limit'}{i18n.t.limits
							.timeUp}{:else if flow.endedBy === 'me'}{i18n.t.meeting.endedByMe}{:else}{i18n.t
							.meeting.endedByHost}{/if}
				</h1>
				{#if flow.endedBy === 'limit'}
					<p class="max-w-md text-ink-muted">{i18n.t.limits.timeUpHint}</p>
				{/if}
				<div class="flex gap-3">
					{#if flow.phase === 'left'}
						<Button variant="secondary" onclick={rejoin} disabled={declining || rejoining}>
							{i18n.t.meeting.rejoin}
						</Button>
					{/if}
					<a class={buttonVariants()} href={resolve('/')}>
						<House class="size-4" aria-hidden="true" />
						{i18n.t.meeting.home}
					</a>
				</div>
				{#if rejoinFailed}
					<p role="alert" class="text-sm text-red-600">{i18n.t.onboarding.failed}</p>
				{/if}
				{#if guest}
					<GuestOffer busy={rejoining} ondeclining={(busy: boolean) => (declining = busy)} />
				{/if}
				{#if flow.transcript}
					<TranscriptView transcript={flow.transcript} />
				{/if}
			</section>
		{:else}
			<PreJoin
				{roomId}
				entry={room.entry}
				isHost={flow.isHost}
				busy={flow.phase === 'joining'}
				autojoin={flow.resuming}
				elsewhere={flow.elsewhere}
				error={flow.error}
				onjoin={(profile: Profile, devices: JoinDevices) => flow.join(profile, devices)}
			/>
		{/if}
	</main>
{/if}
