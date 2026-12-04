<script lang="ts">
	import type { VideoTrack } from 'livekit-client';
	import { cn } from '#lib/utils/cn.ts';

	interface Props {
		track: VideoTrack;
		/** Your own camera is shown mirrored, like a mirror (others see it the right way). */
		mirrored?: boolean;
		class?: string;
	}

	let { track, mirrored = false, class: className }: Props = $props();
	let element = $state<HTMLVideoElement>();
	/**
	 * A phone held upright sends a tall picture: cropped to fill a wide tile, only its middle
	 * would show, magnified several times. It is shown whole instead.
	 */
	let portrait = $state(false);
	const measure = () => {
		if (element) portrait = element.videoHeight > element.videoWidth;
	};

	$effect(() => {
		if (!element) return;
		const video = element;
		track.attach(video);
		return () => {
			track.detach(video);
		};
	});
</script>

<!-- A participant's camera; muted because sound comes from the audio tracks. -->
<video
	bind:this={element}
	class={cn(
		'size-full',
		portrait ? 'object-contain' : 'object-cover',
		mirrored && '-scale-x-100',
		className
	)}
	onresize={measure}
	onloadedmetadata={measure}
	autoplay
	playsinline
	muted
></video>
