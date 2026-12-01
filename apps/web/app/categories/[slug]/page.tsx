import { notFound } from 'next/navigation';

/**
 * Legacy category hub routes are permanently retired (HTTP 410 Gone in middleware.ts).
 */
export default async function RetiredCategoryPage() {
  notFound();
}
