<script lang="ts">
	import { UserPlus } from '@lucide/svelte';
	import { resolve } from '$app/paths';
	import { Button, buttonVariants } from '#lib/components/ui/index.ts';
	import { i18n } from '#lib/i18n/index.ts';
	import { endGuestVisit } from '../guest-api.ts';

	/**
	 * After a call as a guest (ADR 0019): sign up to keep the voice just recorded, or decline
	 * and have it deleted at once.
	 */
	interface Props {
		/** Told while declining runs: nothing else may use the visit meanwhile (rejoin). */
		ondeclining?: (busy: boolean) => void;
		/** Something else is using the visit (rejoining): declining waits. */
		busy?: boolean;
	}

	let { ondeclining, busy = false }: Props = $props();
	let declined = $state(false);
	let declining = $state(false);
	let failed = $state(false);

	/** Hidden only once the voice is really deleted; otherwise the person can try again. */
	async function decline(): Promise<void> {
		failed = false;
		declining = true;
		ondeclining?.(true);
		try {
			await endGuestVisit();
			declined = true;
		} catch {
			failed = true;
		} finally {
			declining = false;
			ondeclining?.(false);
		}
	}
</script>

{#if !declined}
	<aside
		class="w-full max-w-md rounded-xl border border-ink-muted/20 bg-surface p-5 text-start"
		aria-labelledby="guest-offer-title"
	>
		<h2 id="guest-offer-title" class="text-lg font-semibold">
			{i18n.t.meeting.guestOfferTitle}
		</h2>
		<p class="mt-1 text-sm text-ink-muted">{i18n.t.meeting.guestOfferText}</p>
		<div class="mt-4 flex flex-wrap gap-3">
			<a class={buttonVariants()} href={resolve('/signin')}>
				<UserPlus class="size-4" aria-hidden="true" />
				{i18n.t.meeting.guestSignUp}
			</a>
			<Button variant="ghost" onclick={decline} disabled={declining || busy}>
				{i18n.t.meeting.guestNoThanks}
			</Button>
		</div>
		{#if failed}
			<p role="alert" class="mt-3 text-sm text-red-600">{i18n.t.meeting.guestDeclineFailed}</p>
		{/if}
	</aside>
{/if}
