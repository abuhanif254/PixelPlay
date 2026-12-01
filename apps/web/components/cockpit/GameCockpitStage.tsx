'use client';

import React, { useState, useCallback } from 'react';
import type {
  GamePluginManifest,
  RunCompletionPayload,
  TelemetryFrame,
} from '@spielcade/wasm-abi';
import WasmGameHost from './WasmGameHost';
import LiveCompetitiveRail from './LiveCompetitiveRail';
import type { LiveLeaderboardEntry } from '@/hooks/useGameRealtime';
import type { VerifiedSubmissionResult } from '@/lib/wasm/spielcade-host-bridge';

interface GameCockpitStageProps {
  manifest: GamePluginManifest;
  gameId?: string;
  initialLeaderboard: LiveLeaderboardEntry[];
}

/**
 * Split-Stage Game Cockpit:
 * - Left (~72%): Zero-blocking OffscreenCanvas `<WasmGameHost />`
 * - Right (~28%): Live Supabase Realtime `<LiveCompetitiveRail />`
 * - Toggling Theater Mode expands the 3D viewport to 100% width instantaneously.
 */
export default function GameCockpitStage({
  manifest,
  gameId,
  initialLeaderboard,
}: GameCockpitStageProps) {
  const [isTheater, setIsTheater] = useState(false);
  const [liveTelemetry, setLiveTelemetry] = useState<TelemetryFrame | null>(null);
  const [personalBest, setPersonalBest] = useState<number | null>(null);

  const handleRunVerified = useCallback(
    (payload: RunCompletionPayload, verification: VerifiedSubmissionResult | null) => {
      if (personalBest === null || payload.score > personalBest) {
        setPersonalBest(payload.score);
      }
      void verification;
    },
    [personalBest]
  );

  return (
    <div
      className="grid grid-cols-1 lg:grid-cols-12 gap-5 items-stretch"
      style={
        {
          '--game-accent': manifest.theme.accent,
          '--game-accent-glow': manifest.theme.accentGlow,
        } as React.CSSProperties
      }
    >
      <div className={isTheater ? 'lg:col-span-12' : 'lg:col-span-8 xl:col-span-9'}>
        <WasmGameHost
          manifest={manifest}
          isTheater={isTheater}
          onToggleTheater={() => setIsTheater((t) => !t)}
          onTelemetry={setLiveTelemetry}
          onRunVerified={handleRunVerified}
        />
      </div>

      {!isTheater && (
        <div className="lg:col-span-4 xl:col-span-3">
          <LiveCompetitiveRail
            slug={manifest.slug}
            gameId={gameId}
            accentColor={manifest.theme.accent}
            initialEntries={initialLeaderboard}
            liveTelemetry={liveTelemetry}
            personalBest={personalBest}
          />
        </div>
      )}
    </div>
  );
}
