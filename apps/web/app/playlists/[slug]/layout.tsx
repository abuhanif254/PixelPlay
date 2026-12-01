import { Metadata } from 'next';
import { getPlaylistBySlug } from '@/lib/playlists';

export async function generateMetadata({ params }: { params: Promise<{ slug: string }> }): Promise<Metadata> {
  const { slug } = await params;
  const playlist = getPlaylistBySlug(slug);
  const title = playlist
    ? `${playlist.title} — Curated Game Playlist | Spielcade`
    : 'Game Playlist | Spielcade';
  const description = playlist?.description || 'Play curated game playlists on Spielcade.';
  const canonicalUrl = `https://spielcade.com/playlists/${slug}`;

  return {
    title,
    description,
    alternates: {
      canonical: canonicalUrl,
    },
    openGraph: {
      title,
      description,
      url: canonicalUrl,
      siteName: 'Spielcade',
      type: 'website',
    },
  };
}

export default function PlaylistDetailLayout({ children }: { children: React.ReactNode }) {
  return <>{children}</>;
}
