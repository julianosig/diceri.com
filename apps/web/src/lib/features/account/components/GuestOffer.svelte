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
	let declined = $state(false);

	async function decline(): Promise<void> {
		declined = true;
		await endGuestVisit().catch(() => undefined);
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
			<Button variant="ghost" onclick={decline}>{i18n.t.meeting.guestNoThanks}</Button>
		</div>
	</aside>
{/if}
