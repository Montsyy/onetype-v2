import type { Resolution } from "../api/transfer";
import type { ReviewItem } from "../components/ConflictReview.svelte";

export interface MoveReviewRequest {
  name: string;
  folder: string;
  items: ReviewItem[];
}

class MoveReview {
  request = $state<MoveReviewRequest | null>(null);
  #resolve: ((choices: Record<number, Resolution> | null) => void) | null = null;

  ask(request: MoveReviewRequest): Promise<Record<number, Resolution> | null> {
    this.#resolve?.(null);
    this.request = request;
    return new Promise((resolve) => (this.#resolve = resolve));
  }

  finish(choices: Record<number, Resolution> | null): void {
    const resolve = this.#resolve;
    this.#resolve = null;
    this.request = null;
    resolve?.(choices);
  }
}

export const moveReview = new MoveReview();
