package os.yaai.tv

import android.content.Context
import android.graphics.SurfaceTexture
import android.opengl.EGL14.*
import android.opengl.EGLConfig
import android.opengl.GLES30.*
import android.os.Handler
import android.os.HandlerThread
import android.os.SystemClock
import android.view.TextureView
import java.io.IOException

// screen: docs/screens/tv-screensaver.screen.md#lifecycle
// A TextureView participates in the same parent alpha and shade as photographs.
@android.annotation.SuppressLint("ViewConstructor") // Created only for a generated scene, never inflated.
internal class DuskView(
    context: Context, private val scene: DuskScene, private val moving: Boolean,
    primary: Int, private val ready: () -> Unit, private val failed: () -> Unit
) : TextureView(context), TextureView.SurfaceTextureListener {
    private var renderer: Renderer? = null
    var primary = primary
        set(value) {
            if (field == value) return
            field = value
            renderer?.recolor(value)
        }

    init {
        surfaceTextureListener = this
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
    }

    override fun onSurfaceTextureAvailable(texture: SurfaceTexture, width: Int, height: Int) {
        renderer = Renderer(texture, width, height, primary).also { it.start() }
    }

    override fun onSurfaceTextureSizeChanged(texture: SurfaceTexture, width: Int, height: Int) {
        renderer?.resize(width, height)
    }

    override fun onSurfaceTextureUpdated(texture: SurfaceTexture) = Unit

    override fun onSurfaceTextureDestroyed(texture: SurfaceTexture): Boolean {
        renderer?.stop()
        renderer = null
        return false // Renderer releases the texture after unbinding EGL.
    }

    private inner class Renderer(
        val texture: SurfaceTexture, var w: Int, var h: Int, color: Int
    ) {
        private val thread = HandlerThread("Dusk").apply { start() }
        private val queue = Handler(thread.looper)
        private val inputs = scene.inputs()
        private var colors = duskPalette(color, scene.seed)
        private var display = EGL_NO_DISPLAY
        private var surface = EGL_NO_SURFACE
        private var eglContext = EGL_NO_CONTEXT
        private var uniforms = -1
        private var palette = -1
        private var accentCount = -1
        private var size = -1
        private var origin = 0L
        private var broken = false
        private var slowFrames = 0
        private var divisor = 1
        private var presented = false
        private val tick = Runnable { render() }

        fun start() {
            queue.post {
                try {
                    initialize()
                    origin = SystemClock.uptimeMillis()
                    render()
                } catch (_: IOException) {
                    fail()
                } catch (_: RuntimeException) {
                    fail()
                }
            }
        }

        private fun fail() {
            broken = true
            this@DuskView.post { if (renderer === this && isAttachedToWindow) failed() }
        }

        fun recolor(value: Int) {
            queue.post {
                colors = duskPalette(value, scene.seed)
                if (!moving) render()
            }
        }

        fun resize(width: Int, height: Int) {
            queue.post {
                w = maxOf(1, width / divisor)
                h = maxOf(1, height / divisor)
                texture.setDefaultBufferSize(w, h)
                if (!moving) render()
            }
        }

        private fun initialize() {
            display = eglGetDisplay(EGL_DEFAULT_DISPLAY)
            check(eglInitialize(display, null, 0, null, 0))
            val configs = arrayOfNulls<EGLConfig>(1)
            val attrs = intArrayOf(EGL_SURFACE_TYPE, EGL_WINDOW_BIT, EGL_RENDERABLE_TYPE,
                android.opengl.EGLExt.EGL_OPENGL_ES3_BIT_KHR, EGL_RED_SIZE, 8, EGL_GREEN_SIZE, 8,
                EGL_BLUE_SIZE, 8, EGL_NONE)
            check(eglChooseConfig(display, attrs, 0, configs, 0, 1, IntArray(1), 0))
            val config = checkNotNull(configs[0])
            eglContext = eglCreateContext(display, config, EGL_NO_CONTEXT, intArrayOf(EGL_CONTEXT_CLIENT_VERSION, 3, EGL_NONE), 0)
            surface = eglCreateWindowSurface(display, config, texture, intArrayOf(EGL_NONE), 0)
            check(eglMakeCurrent(display, surface, surface, eglContext))
            val program = glCreateProgram()
            val status = IntArray(1)
            fun attach(type: Int, source: String) {
                val shader = glCreateShader(type)
                glShaderSource(shader, source)
                glCompileShader(shader)
                glGetShaderiv(shader, GL_COMPILE_STATUS, status, 0)
                check(status[0] != 0) { glGetShaderInfoLog(shader) }
                glAttachShader(program, shader)
                glDeleteShader(shader)
            }
            attach(GL_VERTEX_SHADER, """#version 300 es
                void main() {
                    vec2 p = vec2(gl_VertexID == 1 ? 3. : -1., gl_VertexID == 2 ? 3. : -1.);
                    gl_Position = vec4(p, 0., 1.);
                }""")
            attach(GL_FRAGMENT_SHADER, resources.openRawResource(R.raw.dusk).bufferedReader().use { it.readText() })
            glLinkProgram(program)
            glGetProgramiv(program, GL_LINK_STATUS, status, 0)
            check(status[0] != 0) { glGetProgramInfoLog(program) }
            glUseProgram(program)
            uniforms = glGetUniformLocation(program, "s[0]")
            palette = glGetUniformLocation(program, "colors[0]")
            accentCount = glGetUniformLocation(program, "accentCount")
            size = glGetUniformLocation(program, "size")
            check(minOf(uniforms, palette, size, accentCount) >= 0)
        }

        private fun render() {
            if (broken) return
            val now = SystemClock.uptimeMillis()
            scene.advance(inputs, if (moving) (now - origin) / 1000f else 0f)
            glViewport(0, 0, w, h)
            glUniform2f(size, w.toFloat(), h.toFloat())
            glUniform1fv(uniforms, inputs.size, inputs, 0)
            glUniform1i(accentCount, colors.size / 3 - 1)
            glUniform3fv(palette, colors.size / 3, colors, 0)
            glDrawArrays(GL_TRIANGLES, 0, 3)
            if (glGetError() != GL_NO_ERROR || !eglSwapBuffers(display, surface)) fail()
            else {
                if (!presented) {
                    presented = true
                    this@DuskView.post { if (renderer === this && isAttachedToWindow) ready() }
                }
                if (moving) schedule(now)
            }
        }

        // Leave room for remote navigation on slow GPUs. Ignore isolated stalls.
        private fun schedule(start: Long) {
            val elapsed = SystemClock.uptimeMillis() - start
            slowFrames = if (elapsed > 66L) slowFrames + 1 else 0
            if (slowFrames >= 3 && h >= 540) {
                divisor *= 2
                w /= 2
                h /= 2
                texture.setDefaultBufferSize(w, h)
                slowFrames = 0
            }
            queue.postAtTime(tick, start + 33L)
        }

        fun stop() {
            queue.removeCallbacksAndMessages(null)
            queue.post {
                if (display != EGL_NO_DISPLAY) {
                    eglMakeCurrent(display, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT)
                    if (surface != EGL_NO_SURFACE) eglDestroySurface(display, surface)
                    if (eglContext != EGL_NO_CONTEXT) eglDestroyContext(display, eglContext)
                    eglTerminate(display)
                }
                eglReleaseThread()
                texture.release()
                thread.quit()
            }
        }
    }
}
