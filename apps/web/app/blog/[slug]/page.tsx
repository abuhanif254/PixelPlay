export const revalidate = 600;

import React, { cache } from 'react';
import { Metadata, ResolvingMetadata } from 'next';
import ArticleHeader from '@/components/article/ArticleHeader';
import ArticleHeroImage from '@/components/article/ArticleHeroImage';
import InThisArticle from '@/components/article/InThisArticle';
import ArticleContent from '@/components/article/ArticleContent';
import ArticleCTA from '@/components/article/ArticleCTA';
import PostNavigation from '@/components/article/PostNavigation';
import CommentsSection from '@/components/article/CommentsSection';

import AuthorCard from '@/components/article/AuthorCard';
import RelatedPostsWidget from '@/components/article/RelatedPostsWidget';
import TableOfContentsWidget from '@/components/article/TableOfContentsWidget';
import NewsletterWidget from '@/components/article/NewsletterWidget';
import TagsWidget from '@/components/article/TagsWidget';

import { createPublicClient } from '@/lib/supabase/server';
import { notFound } from 'next/navigation';
import { getComments, getLikeCount } from '../actions';
import { getBlogPost, getAllBlogPosts } from '@/lib/blogData';
import AdBanner from '@/components/AdBanner';

type Props = {
  params: Promise<{ slug: string }>;
};

// Fetch post helper (deduplicated per request via React.cache)
const getPostData = cache(async (slug: string) => {
  try {
    const supabase = createPublicClient();
    const { data: post } = await supabase
      .from('blog_posts')
      .select(`
        id, title, slug, content, excerpt, cover_image, tags,
        read_time, created_at, status,
        profiles:author_id(username, avatar_url)
      `)
      .eq('slug', slug)
      .maybeSingle();

    if (post && post.status === 'published') {
      const profiles = post.profiles as any;
      return {
        ...post,
        author: profiles?.username || 'Spielcade Team',
        author_avatar: profiles?.avatar_url || '',
      };
    }
  } catch (err) {
    console.warn('[BlogPost] Supabase query error:', err);
  }

  // Fallback to static curated blog articles registry
  const curated = getBlogPost(slug);
  if (curated) {
    return {
      id: `curated-${curated.slug}`,
      title: curated.title,
      slug: curated.slug,
      content: curated.content,
      excerpt: curated.description,
      cover_image: curated.coverImage,
      tags: curated.keywords,
      read_time: curated.readTime ?? 6,
      created_at: curated.date,
      status: 'published',
      author: curated.author.name,
      author_avatar: curated.author.avatar || '',
    };
  }

  return null;
});

export async function generateMetadata(
  { params }: Props,
  parent: ResolvingMetadata
): Promise<Metadata> {
  const { slug } = await params;
  const post = await getPostData(slug);
  
  if (!post) {
    return {
      title: 'Post Not Found | Spielcade',
    };
  }

  const defaultImage = '/games/cyber-canyon-drift/cover-og.jpg';
  const coverImage = post.cover_image || defaultImage;

  return {
    title: `${post.title} | Spielcade`,
    description: post.excerpt,
    keywords: post.tags,
    alternates: {
      canonical: `https://spielcade.com/blog/${post.slug}`,
    },
    openGraph: {
      title: `${post.title} | Spielcade`,
      description: post.excerpt,
      url: `https://spielcade.com/blog/${post.slug}`,
      siteName: 'Spielcade Games',
      images: [
        {
          url: coverImage,
          width: 1200,
          height: 630,
          alt: post.title,
        },
      ],
      type: 'article',
      publishedTime: post.created_at,
      authors: [post.author],
    },
    twitter: {
      card: 'summary_large_image',
      title: `${post.title} | Spielcade`,
      description: post.excerpt,
      images: [coverImage],
    },
  };
}

export default async function SingleArticlePage({ params }: Props) {
  const { slug } = await params;
  const post = await getPostData(slug);

  if (!post) {
    notFound();
  }

  // Fetch public engagement data and adjacent/related posts in parallel without cookies()
  const supabase = createPublicClient();
  const [comments, likeCount, relatedRes, prevRes, nextRes] = await Promise.all([
    getComments(post.id),
    getLikeCount(post.id),
    supabase
      .from('blog_posts')
      .select('id, title, slug, cover_image, tags, created_at')
      .eq('status', 'published')
      .neq('slug', slug)
      .limit(4),
    supabase
      .from('blog_posts')
      .select('title, slug, cover_image')
      .eq('status', 'published')
      .lt('created_at', post.created_at)
      .order('created_at', { ascending: false })
      .limit(1)
      .maybeSingle(),
    supabase
      .from('blog_posts')
      .select('title, slug, cover_image')
      .eq('status', 'published')
      .gt('created_at', post.created_at)
      .order('created_at', { ascending: true })
      .limit(1)
      .maybeSingle(),
  ]);

  const userHasLiked = false;
  const allCurated = getAllBlogPosts();
  const otherCurated = allCurated.filter(p => p.slug !== slug);

  const relatedPosts = (relatedRes.data && relatedRes.data.length > 0)
    ? relatedRes.data
    : otherCurated.slice(0, 4).map(p => ({
        id: `curated-${p.slug}`,
        title: p.title,
        slug: p.slug,
        cover_image: p.coverImage,
        tags: p.keywords,
        created_at: p.date,
      }));

  const currentIndex = allCurated.findIndex(p => p.slug === slug);
  const prevPost = prevRes.data || (currentIndex > 0 ? {
    title: allCurated[currentIndex - 1].title,
    slug: allCurated[currentIndex - 1].slug,
    cover_image: allCurated[currentIndex - 1].coverImage,
  } : null);

  const nextPost = nextRes.data || (currentIndex >= 0 && currentIndex < allCurated.length - 1 ? {
    title: allCurated[currentIndex + 1].title,
    slug: allCurated[currentIndex + 1].slug,
    cover_image: allCurated[currentIndex + 1].coverImage,
  } : (currentIndex === -1 && allCurated.length > 0 ? {
    title: allCurated[0].title,
    slug: allCurated[0].slug,
    cover_image: allCurated[0].coverImage,
  } : null));

  const coverImage = post.cover_image || '/games/cyber-canyon-drift/cover-og.jpg';
  const absCoverImage = coverImage.startsWith('http')
    ? coverImage
    : `https://spielcade.com${coverImage.startsWith('/') ? '' : '/'}${coverImage}`;

  return (
    <div className="min-h-screen bg-[#06070B] text-[#F4F5F8] pt-24 pb-20 transition-colors">
      <script
        type="application/ld+json"
        dangerouslySetInnerHTML={{
          __html: JSON.stringify([
            {
              "@context": "https://schema.org",
              "@type": "BlogPosting",
              "headline": post.title,
              "description": post.excerpt,
              "image": [absCoverImage],
              "datePublished": post.created_at,
              "dateModified": post.created_at,
              "mainEntityOfPage": {
                "@type": "WebPage",
                "@id": `https://spielcade.com/blog/${post.slug}`
              },
              "publisher": {
                "@type": "Organization",
                "name": "Spielcade",
                "url": "https://spielcade.com",
                "logo": {
                  "@type": "ImageObject",
                  "url": "https://spielcade.com/logo.png"
                }
              },
              "author": [{
                  "@type": "Person",
                  "name": post.author,
                  "url": "https://spielcade.com/about"
              }]
            },
            {
              "@context": "https://schema.org",
              "@type": "BreadcrumbList",
              "itemListElement": [
                {
                  "@type": "ListItem",
                  "position": 1,
                  "name": "Home",
                  "item": "https://spielcade.com/"
                },
                {
                  "@type": "ListItem",
                  "position": 2,
                  "name": "Blog",
                  "item": "https://spielcade.com/blog"
                },
                {
                  "@type": "ListItem",
                  "position": 3,
                  "name": post.title,
                  "item": `https://spielcade.com/blog/${post.slug}`
                }
              ]
            }
          ])
        }}
      />
      <div className="container mx-auto px-4 md:px-6 lg:px-8 max-w-[1200px]">
        
        <div className="grid grid-cols-1 lg:grid-cols-12 gap-8 lg:gap-12">
          
          {/* Main Content Column */}
          <div className="lg:col-span-8 flex flex-col">
            <ArticleHeader post={post} likeCount={likeCount} hasLiked={userHasLiked} />
            <ArticleHeroImage post={post} />
            {/* Hiding InThisArticle for now since ToC usually relies on parsing markdown */}
            {/* <InThisArticle /> */}
            <ArticleContent content={post.content} />
            {/* Policy-Safe Below-Content Ad Container (renders null until NEXT_PUBLIC_ADSENSE_ENABLED=true) */}
            <AdBanner width={728} height={90} slotName="blog-below-article" />
            <ArticleCTA />
            <PostNavigation prev={prevPost} next={nextPost} />
            <CommentsSection postId={post.id} comments={comments} />
          </div>

          {/* Right Sidebar Column */}
          <div className="lg:col-span-4 flex flex-col gap-0">
            {/* <AuthorCard /> */}
            <RelatedPostsWidget posts={relatedPosts} />
            
            {/* Sticky Container for the rest of the sidebar */}
            <div className="sticky top-24">
              <TableOfContentsWidget />
              <NewsletterWidget />
              <TagsWidget />
            </div>
          </div>

        </div>

      </div>
    </div>
  );
}
