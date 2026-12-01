import Link from 'next/link';
import { Gamepad2 } from 'lucide-react';
import { redirect } from 'next/navigation';
import { createClient } from '@/lib/supabase/server';
import AuthForm from './AuthForm';
import { Metadata } from 'next';

export const metadata: Metadata = {
  title: 'Sign In | Spielcade',
  robots: { index: false, follow: false },
};

export default async function LoginPage({
  searchParams,
}: {
  searchParams: Promise<{ message?: string }>;
}) {
  const resolvedSearchParams = await searchParams;
  const supabase = await createClient();

  const { data: authData } = await supabase.auth.getUser();
  if (authData?.user) {
    return redirect('/profile');
  }

  return (
    <div className="min-h-screen bg-[#06070B] flex flex-col justify-center py-12 sm:px-6 lg:px-8 relative overflow-hidden">
      <div className="absolute top-[-20%] left-[-10%] w-[50%] h-[50%] bg-cyan-500/10 blur-[140px] rounded-full pointer-events-none" />
      <div className="absolute bottom-[-20%] right-[-10%] w-[50%] h-[50%] bg-rose-500/10 blur-[140px] rounded-full pointer-events-none" />

      <div className="sm:mx-auto sm:w-full sm:max-w-md relative z-10">
        <div className="flex justify-center">
          <Link href="/" className="flex items-center space-x-3 group">
            <div className="w-11 h-11 bg-white/5 border border-white/10 rounded-xl flex items-center justify-center group-hover:border-cyan-400/50 transition-all">
              <Gamepad2 className="w-6 h-6 text-cyan-400" />
            </div>
            <span className="text-2xl font-display font-bold tracking-tight text-white">
              SPIELCADE
            </span>
          </Link>
        </div>
      </div>

      <div className="mt-8 sm:mx-auto sm:w-full sm:max-w-md relative z-10">
        <AuthForm message={resolvedSearchParams?.message} />
      </div>
    </div>
  );
}
