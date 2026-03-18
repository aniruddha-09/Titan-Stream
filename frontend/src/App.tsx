import React, { useEffect, useState, useRef } from 'react';
import useWebSocket, { ReadyState } from 'react-use-websocket';
import { Terminal, Activity, Server, Cpu, Navigation2, Zap, BarChart2 } from 'lucide-react';
import { AreaChart, Area, XAxis, YAxis, Tooltip, ResponsiveContainer } from 'recharts';

// If deployed on Vercel, use window.location syntax, otherwise use standard.
// Environment-aware backend host resolution
const PROD_HOST = (import.meta as any).env.VITE_API_HOST || '127.0.0.1';
const WS_URL = `ws://${PROD_HOST}:8081/ws`;

interface StatsMessage {
  type: string;
  pps: number;
  memory_saturation: number;
  buffer_count: number;
}

interface LogEntry {
  id: number;
  text: string;
  isAlert?: boolean;
}

interface ChartDataPoint {
  time: string;
  pps: number;
}

function App() {
  const [stats, setStats] = useState<StatsMessage>({ type: 'stats', pps: 0, memory_saturation: 0, buffer_count: 0 });
  const [logs, setLogs] = useState<LogEntry[]>([]);
  const [query, setQuery] = useState('STATS');
  const [chartData, setChartData] = useState<ChartDataPoint[]>([]);
  const logEndRef = useRef<HTMLDivElement>(null);
  const logIdRef = useRef(0);
  const [activeNodes, setActiveNodes] = useState<Set<string>>(new Set());
  const [autoScroll, setAutoScroll] = useState(true);

  const handleScroll = (e: React.UIEvent<HTMLDivElement>) => {
    const { scrollTop, scrollHeight, clientHeight } = e.currentTarget;
    setAutoScroll(scrollHeight - scrollTop - clientHeight < 50);
  };

  const { sendMessage, lastMessage, readyState } = useWebSocket(WS_URL, {
    shouldReconnect: () => true,
    reconnectInterval: 1000,
  });

  useEffect(() => {
    if (lastMessage !== null) {
      try {
        const data = JSON.parse(lastMessage.data);
        if (data.type === 'stats') {
          setStats(data);
          
          // Update Chart Data
          setChartData(prev => {
            const newData = [...prev, { time: new Date().toLocaleTimeString(), pps: data.pps }];
            if (newData.length > 20) newData.shift(); // Keep last 20 seconds
            return newData;
          });

          // Simulate flashing nodes on map based on pps
          if (data.pps > 0) {
            const newNodes = new Set<string>();
            const numNodes = Math.min(10, Math.ceil(data.pps / 100));
            for (let i = 0; i < numNodes; i++) {
              newNodes.add(`${Math.floor(Math.random() * 20)}-${Math.floor(Math.random() * 20)}`);
            }
            setActiveNodes(newNodes);
            setTimeout(() => setActiveNodes(new Set()), 500); // clear after 500ms
            
            addLog(`[INGEST] Received batch: ${data.pps} packets`, false);
          }
        }
      } catch (e) {
        // Direct text log from query or system
        addLog(lastMessage.data, lastMessage.data.includes('[ERROR]') || lastMessage.data.includes('[ALERT]'));
      }
    }
  }, [lastMessage]);

  useEffect(() => {
    if (readyState === ReadyState.OPEN) {
      addLog('[SYSTEM] Connected to Titan-Stream Core', false);
    } else if (readyState === ReadyState.CLOSED) {
      addLog('[ALERT] Disconnected from Core. Reconnecting...', true);
    }
  }, [readyState]);

  useEffect(() => {
    if (autoScroll) {
      logEndRef.current?.scrollIntoView({ behavior: 'auto' });
    }
  }, [logs, autoScroll]);

  const addLog = (text: string, isAlert: boolean) => {
    const id = logIdRef.current++;
    setLogs(prev => [...prev.slice(-49), { id, text, isAlert }]);
  };

  const handleQuery = (e: React.FormEvent) => {
    e.preventDefault();
    if (!query.trim()) return;
    sendMessage(query);
    addLog(`> ${query}`, false);
    setQuery('');
  };

  const connectionStatus = {
    [ReadyState.CONNECTING]: 'CONNECTING',
    [ReadyState.OPEN]: 'ONLINE',
    [ReadyState.CLOSING]: 'CLOSING',
    [ReadyState.CLOSED]: 'OFFLINE',
    [ReadyState.UNINSTANTIATED]: 'UNINSTANTIATED',
  }[readyState];

  return (
    <div className="min-h-screen p-4 flex flex-col gap-4">
      {/* Header */}
      <header className="flex justify-between items-end border-b-2 border-[#39FF14] pb-2">
        <div>
          <h1 className="text-4xl font-bold tracking-widest terminal-glow flex items-center gap-3">
            <Zap className="w-10 h-10" />
            TITAN-STREAM
          </h1>
          <p className="text-sm opacity-80 mt-1 uppercase tracking-widest">High-Throughput Analytics Database // v1.0.0 Production</p>
        </div>
        <div className="text-right">
          <div className="flex items-center gap-2 justify-end">
            <div className={`w-3 h-3 rounded-full ${readyState === ReadyState.OPEN ? 'bg-[#39FF14] neon-glow' : 'bg-[#FFEA00] alert-glow'}`}></div>
            <span className="font-bold tracking-wider">{connectionStatus}</span>
          </div>
          <p className="text-xs uppercase mt-1">WS: 8081 / UDP: 8080 / REST: 8081</p>
        </div>
      </header>

      {/* Main Content */}
      <main className="flex-1 grid grid-cols-1 lg:grid-cols-3 gap-6">
        
        {/* Left Column - Map & Gauges */}
        <div className="lg:col-span-2 flex flex-col gap-6">
          
          {/* Gauges */}
          <div className="grid grid-cols-2 gap-4">
            <div className="border border-[#39FF14] p-4 bg-[#0B0B0B] bg-opacity-80 relative overflow-hidden flex flex-col">
              <div className="flex justify-between items-start mb-2">
                <h2 className="text-xl font-bold flex items-center gap-2">
                  <Activity className="w-5 h-5" />
                  NETWORK LOAD (PPS)
                </h2>
                <span className="text-3xl font-bold terminal-glow">{stats.pps.toLocaleString()}</span>
              </div>
              
              <div className="flex-1 min-h-[100px] w-full mt-2 border-t border-gray-800 pt-2">
                <ResponsiveContainer width="100%" height="100%">
                  <AreaChart data={chartData}>
                    <defs>
                      <linearGradient id="colorPps" x1="0" y1="0" x2="0" y2="1">
                        <stop offset="5%" stopColor="#39FF14" stopOpacity={0.8}/>
                        <stop offset="95%" stopColor="#39FF14" stopOpacity={0}/>
                      </linearGradient>
                    </defs>
                    <Tooltip contentStyle={{ backgroundColor: '#0B0B0B', border: '1px solid #39FF14', color: '#39FF14' }} />
                    <Area type="monotone" dataKey="pps" stroke="#39FF14" fillOpacity={1} fill="url(#colorPps)" isAnimationActive={false} />
                  </AreaChart>
                </ResponsiveContainer>
              </div>
            </div>

            <div className="border border-[#39FF14] p-4 bg-[#0B0B0B] bg-opacity-80 relative overflow-hidden flex flex-col justify-between">
              <div>
                <div className="flex justify-between items-start mb-4">
                  <h2 className="text-xl font-bold flex items-center gap-2">
                    <Cpu className="w-5 h-5" />
                    BUFFER SATURATION
                  </h2>
                  <span className="text-3xl font-bold terminal-glow">{(stats.memory_saturation * 100).toFixed(1)}%</span>
                </div>
                <div className="h-2 w-full bg-gray-900 rounded overflow-hidden">
                  <div 
                    className={`h-full transition-all duration-300 ${stats.memory_saturation > 0.8 ? 'bg-[#FFEA00] alert-glow' : 'bg-[#39FF14] neon-glow'}`}
                    style={{ width: `${stats.memory_saturation * 100}%` }}
                  ></div>
                </div>
                <p className="text-xs mt-2 text-right">{stats.buffer_count.toLocaleString()} / 1,000,000</p>
              </div>
              <div className="mt-4 pt-4 border-t border-gray-800">
                <h3 className="text-sm font-bold text-gray-500 mb-2 flex items-center gap-2">
                  <Server className="w-4 h-4" /> PERSISTENT STORAGE (SQLITE)
                </h3>
                 <p className="text-xs text-[#39FF14]">Connected. Flushing {'>'} 500 events asynchronously.</p>
              </div>
            </div>
          </div>

          {/* Map */}
          <div className="flex-1 border border-[#39FF14] flex flex-col relative min-h-[300px]">
            <div className="p-2 border-b border-[#39FF14] bg-[#39FF14] bg-opacity-10 flex items-center gap-2">
              <Navigation2 className="w-4 h-4" />
              <h2 className="font-bold">LIVE STREAM MAP (SPATIAL INDEX)</h2>
            </div>
            <div className="flex-1 grid grid-cols-20 grid-rows-20 gap-1 p-4 bg-black" style={{ display: 'grid', gridTemplateColumns: 'repeat(20, minmax(0, 1fr))', gridTemplateRows: 'repeat(20, minmax(0, 1fr))' }}>
              {Array.from({ length: 400 }).map((_, i) => {
                const x = i % 20;
                const y = Math.floor(i / 20);
                const isActive = activeNodes.has(`${x}-${y}`);
                return (
                  <div 
                    key={i} 
                    className={`w-full h-full border border-gray-900 transition-colors duration-200 ${isActive ? 'bg-[#FFEA00] alert-glow' : 'bg-transparent'}`}
                  />
                );
              })}
            </div>
            {/* Grid Overlay Effects */}
            <div className="absolute inset-0 pointer-events-none border border-[#39FF14] opacity-20" style={{ backgroundImage: 'linear-gradient(#39FF14 1px, transparent 1px), linear-gradient(90deg, #39FF14 1px, transparent 1px)', backgroundSize: '40px 40px' }}></div>
          </div>
        </div>

        {/* Right Column - Logs */}
        <div className="border border-[#39FF14] flex flex-col h-[70vh] lg:h-auto top-glow">
          <div className="p-2 border-b border-[#39FF14] flex items-center gap-2 bg-[#39FF14] bg-opacity-10">
            <Terminal className="w-5 h-5" />
            <h2 className="font-bold">TERMINAL LOG</h2>
          </div>
          
          <div 
            className="flex-1 overflow-y-auto p-4 space-y-1 text-sm font-mono relative"
            onScroll={handleScroll}
          >
            {!autoScroll && (
              <div 
                className="sticky top-0 bg-[#0B0B0B] text-[#FFEA00] text-xs px-2 py-1 mb-2 text-center border border-[#FFEA00] opacity-90 z-10 cursor-pointer shadow-lg hover:bg-[#FFEA00] hover:text-black transition-colors font-bold"
                onClick={() => { setAutoScroll(true); logEndRef.current?.scrollIntoView(); }}
              >
                AUTO-SCROLL PAUSED. CLICK TO RESUME &darr;
              </div>
            )}
            {logs.map((log) => (
              <div key={log.id} className={`${log.isAlert ? 'text-[#FFEA00]' : 'text-[#39FF14]'}`}>
                <span className="opacity-50 mr-2">[{new Date().toISOString().split('T')[1].slice(0, 12)}]</span>
                <span>{log.text}</span>
              </div>
            ))}
            <div ref={logEndRef} />
          </div>
        </div>

      </main>

      {/* Query Engine */}
      <footer className="mt-auto">
        <form onSubmit={handleQuery} className="border-2 border-[#FFEA00] alert-glow p-1 flex">
          <span className="bg-[#FFEA00] text-black font-bold px-4 flex items-center gap-2"><BarChart2 className="w-4 h-4"/> QUERY &gt;</span>
          <input 
            type="text" 
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            className="flex-1 bg-transparent border-none outline-none text-[#FFEA00] px-4 font-mono font-bold w-full uppercase"
            placeholder="GET WHERE cam_id = 1 AND object = 2"
          />
          <button type="submit" className="bg-transparent text-[#FFEA00] px-4 hover:bg-[#FFEA00] hover:text-black transition-colors font-bold">
            EXECUTE
          </button>
        </form>
      </footer>
    </div>
  );
}

export default App;
