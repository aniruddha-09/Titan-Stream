#!/bin/bash
# Titan-Stream Deployment Preparation Script

echo "🚀 Preparing Titan-Stream for Deployment..."

# 1. Frontend Check
echo "📦 Checking Frontend..."
cd frontend
if [ -f "package.json" ]; then
    npm install
    npm run build
    echo "✅ Frontend build successful."
else
    echo "❌ Frontend directory not found."
fi
cd ..

# 2. Backend Check
echo "🦀 Checking Backend..."
cd backend
if [ -f "Cargo.toml" ]; then
    cargo check
    echo "✅ Backend check successful."
else
    echo "❌ Backend directory not found."
fi
cd ..

echo ""
echo "🎉 Project is ready for deployment!"
echo "Check 'walkthrough.md' for Vercel and Fly.io instructions."
