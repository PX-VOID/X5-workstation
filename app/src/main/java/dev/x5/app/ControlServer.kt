package dev.x5.app

import android.util.Log
import java.io.BufferedReader
import java.io.InputStreamReader
import java.io.PrintWriter
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket

/**
 * Loopback line control channel so shell jobs can drive the tiling manager
 * (the `x5` shell builtin connects to 127.0.0.1:<port> and sends
 * "<token>\t<command>").
 */
class ControlServer(private val handler: (String) -> String) {
    private var serverSocket: ServerSocket? = null
    private var thread: Thread? = null
    @Volatile
    private var running = false
    var port: Int = 0
        private set

    fun start(): Int {
        return try {
            val s = ServerSocket(0, 8, InetAddress.getByName("127.0.0.1"))
            serverSocket = s
            port = s.localPort
            running = true
            thread = Thread({ acceptLoop(s) }, "x5-control").apply {
                isDaemon = true
                start()
            }
            port
        } catch (e: Exception) {
            Log.w("X5", "control server start failed: ${e.message}")
            0
        }
    }

    private fun acceptLoop(s: ServerSocket) {
        while (running) {
            try {
                val client = s.accept()
                Thread({ handleClient(client) }, "x5-ctl-client").apply {
                    isDaemon = true
                    start()
                }
            } catch (_: Exception) {
                if (!running) break
            }
        }
    }

    private fun handleClient(socket: Socket) {
        try {
            socket.soTimeout = 5000
            val reader = BufferedReader(
                InputStreamReader(socket.getInputStream(), Charsets.UTF_8)
            )
            val writer = PrintWriter(socket.getOutputStream(), true)
            val line = reader.readLine() ?: return
            val reply = try {
                handler(line)
            } catch (e: Exception) {
                "err: ${e.message}"
            }
            writer.println(reply.replace('\n', ' ').replace('\r', ' '))
            writer.flush()
        } catch (_: Exception) {
        } finally {
            try {
                socket.close()
            } catch (_: Exception) {
            }
        }
    }

    fun stop() {
        running = false
        try {
            serverSocket?.close()
        } catch (_: Exception) {
        }
        serverSocket = null
    }
}
