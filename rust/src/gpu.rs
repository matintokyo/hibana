//! One surface, full device pixels. WebGPU on iOS Safari is Metal. WebGL2 is the
//! fallback and is also implemented on Metal inside WebKit.

use std::sync::Arc;

use winit::window::Window;

use crate::atlas::{Art, Image};
use crate::draw::{Frame, Inst, Sprite, TEX_ARCH, TEX_FAR, TEX_FONT, TEX_MIST, TEX_NEAR, TEX_PROPS, TEX_TILE};
use crate::marks::PlaneVert;

const MAX_SPRITES: usize = 2048;
const MAX_PLANE: usize = 8192;

pub struct Gpu {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    cam_buf: wgpu::Buffer,
    sky_buf: wgpu::Buffer,
    cam_bg: wgpu::BindGroup,
    sky_bg: wgpu::BindGroup,
    sprite_alpha: wgpu::RenderPipeline,
    sprite_add: wgpu::RenderPipeline,
    sky_pipe: wgpu::RenderPipeline,
    plane_pipe: wgpu::RenderPipeline,
    instance_buf: wgpu::Buffer,
    plane_buf: wgpu::Buffer,
    #[allow(dead_code)]
    views: [wgpu::TextureView; 7],
    // Texture handles must stay alive. Dropping one destroys the GPU image
    // even while a view of it is still bound.
    #[allow(dead_code)]
    keep: Vec<wgpu::Texture>,
    tex_bgs: [wgpu::BindGroup; 7],
    tile_tex: wgpu::Texture,
    arch_tex: wgpu::Texture,
    tiles: [Image; 4],
    arches: [Image; 4],
    act: usize,
    pub backend: String,
}

impl Gpu {
    pub async fn new(window: Arc<Window>, art: &Art) -> Result<Self, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: preferred_backends(),
            flags: wgpu::InstanceFlags::default(),
            dx12_shader_compiler: Default::default(),
            gles_minor_version: wgpu::Gles3MinorVersion::Automatic,
        });
        let surface = instance.create_surface(window.clone()).map_err(|e| e.to_string())?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
            .ok_or_else(|| "no GPU adapter".to_string())?;
        let info = adapter.get_info();
        let backend = format!("{:?}", info.backend);
        let device_limits = adapter.limits();
        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("hibana"),
                    required_features: wgpu::Features::empty(),
                    required_limits: device_limits,
                    memory_hints: Default::default(),
                },
                None,
            )
            .await
            .map_err(|e| e.to_string())?;

        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);
        let present = caps
            .present_modes
            .iter()
            .copied()
            .find(|m| *m == wgpu::PresentMode::Fifo)
            .unwrap_or(caps.present_modes[0]);
        let size = window.inner_size();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: present,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        let cam_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("cam"),
            size: 256,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sky_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sky"),
            size: 256,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let cam_layout = uniform_layout(&device, wgpu::ShaderStages::VERTEX_FRAGMENT);
        let sky_layout = uniform_layout(&device, wgpu::ShaderStages::FRAGMENT);
        let tex_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tex"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let cam_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("cam"),
            layout: &cam_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: cam_buf.as_entire_binding() }],
        });
        let sky_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sky"),
            layout: &sky_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: sky_buf.as_entire_binding() }],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("linear"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });

        let (props_tex, props_view) = make_tex(&device, &queue, &art.props);
        let (font_tex, font_view) = make_tex(&device, &queue, &art.font);
        let (tile_tex, tile_view) = make_tex(&device, &queue, &art.tiles[0]);
        let (arch_tex, arch_view) = make_tex(&device, &queue, &art.arches[0]);
        let (far_tex, far_view) = make_tex(&device, &queue, &art.ridge_far);
        let (near_tex, near_view) = make_tex(&device, &queue, &art.ridge_near);
        let (mist_tex, mist_view) = make_tex(&device, &queue, &art.mist);
        let keep = vec![props_tex, font_tex, far_tex, near_tex, mist_tex];
        let views = [props_view, font_view, tile_view, arch_view, far_view, near_view, mist_view];
        let tex_bgs = std::array::from_fn(|i| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("tex-bg"),
                layout: &tex_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&views[i]) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
                ],
            })
        });

        let sprite_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sprite"),
            source: wgpu::ShaderSource::Wgsl(include_str!("sprite.wgsl").into()),
        });
        let sky_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sky"),
            source: wgpu::ShaderSource::Wgsl(include_str!("sky.wgsl").into()),
        });
        let plane_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("plane"),
            source: wgpu::ShaderSource::Wgsl(include_str!("plane.wgsl").into()),
        });
        let sprite_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sprite"),
            bind_group_layouts: &[&cam_layout, &tex_layout],
            push_constant_ranges: &[],
        });
        let sky_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sky"),
            bind_group_layouts: &[&sky_layout],
            push_constant_ranges: &[],
        });
        let plane_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("plane"),
            bind_group_layouts: &[&cam_layout],
            push_constant_ranges: &[],
        });
        let buffers = [wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Inst>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4],
        }];
        let sprite_alpha = sprite_pipeline(&device, &sprite_layout, &sprite_shader, &buffers, format, false);
        let sprite_add = sprite_pipeline(&device, &sprite_layout, &sprite_shader, &buffers, format, true);
        let sky_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sky"),
            layout: Some(&sky_pl),
            vertex: wgpu::VertexState {
                module: &sky_shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &sky_shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview: None,
            cache: None,
        });
        let plane_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("plane"),
            layout: Some(&plane_pl),
            vertex: wgpu::VertexState {
                module: &plane_shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<PlaneVert>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x4],
                }],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &plane_shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });

        let instance_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("instances"),
            size: (MAX_SPRITES * std::mem::size_of::<Inst>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let plane_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("plane"),
            size: (MAX_PLANE * std::mem::size_of::<PlaneVert>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Ok(Self {
            surface,
            device,
            queue,
            config,
            cam_buf,
            sky_buf,
            cam_bg,
            sky_bg,
            sprite_alpha,
            sprite_add,
            sky_pipe,
            plane_pipe,
            instance_buf,
            plane_buf,
            views,
            keep,
            tex_bgs,
            tile_tex,
            arch_tex,
            tiles: [
                clone_img(&art.tiles[0]),
                clone_img(&art.tiles[1]),
                clone_img(&art.tiles[2]),
                clone_img(&art.tiles[3]),
            ],
            arches: [
                clone_img(&art.arches[0]),
                clone_img(&art.arches[1]),
                clone_img(&art.arches[2]),
                clone_img(&art.arches[3]),
            ],
            act: 0,
            backend,
        })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 || (self.config.width == width && self.config.height == height) {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
    }

    pub fn render(&mut self, frame: &Frame) {
        if frame.act != self.act {
            self.act = frame.act % 4;
            upload(&self.queue, &self.tile_tex, &self.tiles[self.act]);
            upload(&self.queue, &self.arch_tex, &self.arches[self.act]);
        }
        self.queue.write_buffer(&self.cam_buf, 0, bytemuck::bytes_of(&frame.cam));
        self.queue.write_buffer(&self.sky_buf, 0, bytemuck::bytes_of(&frame.sky));
        let plane_n = frame.plane.len().min(MAX_PLANE);
        if plane_n > 0 {
            self.queue.write_buffer(&self.plane_buf, 0, bytemuck::cast_slice(&frame.plane[..plane_n]));
        }
        // Pack every sprite before the pass starts. The pass only issues draws
        // for ranges that actually contain something.
        let mut ranges: Vec<DrawRange> = Vec::with_capacity(48);
        let mut cursor = 0usize;
        cursor = self.pack(&frame.back.sprites, cursor, &mut ranges);
        let front_at = ranges.len();
        cursor = self.pack(&frame.front.sprites, cursor, &mut ranges);
        let hud_at = ranges.len();
        let _ = self.pack(&frame.hud.sprites, cursor, &mut ranges);

        let output = match self.surface.get_current_texture() {
            Ok(tex) => tex,
            Err(wgpu::SurfaceError::Lost) | Err(wgpu::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.config);
                return;
            }
            Err(_) => return,
        };
        let view = output.texture.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("frame"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.02, g: 0.03, b: 0.05, a: 1.0 }), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.sky_pipe);
            pass.set_bind_group(0, &self.sky_bg, &[]);
            pass.draw(0..3, 0..1);
            self.draw_ranges(&mut pass, &ranges[..front_at]);
            if plane_n > 0 {
                pass.set_pipeline(&self.plane_pipe);
                pass.set_bind_group(0, &self.cam_bg, &[]);
                pass.set_vertex_buffer(0, self.plane_buf.slice(..));
                pass.draw(0..plane_n as u32, 0..1);
            }
            self.draw_ranges(&mut pass, &ranges[front_at..hud_at]);
            self.draw_ranges(&mut pass, &ranges[hud_at..]);
        }
        self.queue.submit(Some(encoder.finish()));
        output.present();
    }

    fn pack(&mut self, sprites: &[Sprite], mut cursor: usize, ranges: &mut Vec<DrawRange>) -> usize {
        for additive in [false, true] {
            let mut i = 0;
            while i < sprites.len() {
                if sprites[i].add != additive {
                    i += 1;
                    continue;
                }
                let tex = sprites[i].tex;
                let begin = cursor;
                while i < sprites.len() && sprites[i].add == additive && sprites[i].tex == tex {
                    if cursor >= MAX_SPRITES {
                        break;
                    }
                    let byte = (cursor * std::mem::size_of::<Inst>()) as u64;
                    self.queue.write_buffer(&self.instance_buf, byte, bytemuck::bytes_of(&sprites[i].inst));
                    cursor += 1;
                    i += 1;
                }
                let count = cursor - begin;
                if count > 0 {
                    ranges.push(DrawRange { first: begin as u32, count: count as u32, tex, add: additive });
                }
                if cursor >= MAX_SPRITES {
                    return cursor;
                }
            }
        }
        cursor
    }

    fn draw_ranges<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, ranges: &'a [DrawRange]) {
        for range in ranges {
            if range.count == 0 {
                continue;
            }
            pass.set_pipeline(if range.add { &self.sprite_add } else { &self.sprite_alpha });
            pass.set_bind_group(0, &self.cam_bg, &[]);
            let tex_i = (range.tex as usize).min(self.tex_bgs.len() - 1);
            pass.set_bind_group(1, &self.tex_bgs[tex_i], &[]);
            pass.set_vertex_buffer(0, self.instance_buf.slice(..));
            pass.draw(0..6, range.first..range.first + range.count);
        }
    }
}

struct DrawRange {
    first: u32,
    count: u32,
    tex: u8,
    add: bool,
}

fn preferred_backends() -> wgpu::Backends {
    #[cfg(target_arch = "wasm32")]
    {
        let force_gl = web_sys::window()
            .and_then(|w| w.location().search().ok())
            .map(|s| s.contains("gl=1"))
            .unwrap_or(false);
        if force_gl {
            return wgpu::Backends::GL;
        }
    }
    wgpu::Backends::all()
}

fn uniform_layout(device: &wgpu::Device, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("uniform"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    })
}

fn sprite_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    buffers: &[wgpu::VertexBufferLayout],
    format: wgpu::TextureFormat,
    additive: bool,
) -> wgpu::RenderPipeline {
    let blend = if additive {
        wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::OVER,
        }
    } else {
        wgpu::BlendState::ALPHA_BLENDING
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(if additive { "sprite-add" } else { "sprite" }),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers,
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(blend),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview: None,
        cache: None,
    })
}

fn make_tex(device: &wgpu::Device, queue: &wgpu::Queue, img: &Image) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: img.w.max(1), height: img.h.max(1), depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    upload(queue, &texture, img);
    let view = texture.create_view(&Default::default());
    (texture, view)
}

fn upload(queue: &wgpu::Queue, texture: &wgpu::Texture, img: &Image) {
    let align = 256u32;
    let row = img.w * 4;
    let padded = row.div_ceil(align) * align;
    let mut data = vec![0u8; padded as usize * img.h as usize];
    for y in 0..img.h {
        let src = (y * row) as usize;
        let dst = (y * padded) as usize;
        data[dst..dst + row as usize].copy_from_slice(&img.rgba[src..src + row as usize]);
    }
    queue.write_texture(
        wgpu::ImageCopyTexture { texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        &data,
        wgpu::ImageDataLayout { offset: 0, bytes_per_row: Some(padded), rows_per_image: Some(img.h) },
        wgpu::Extent3d { width: img.w, height: img.h, depth_or_array_layers: 1 },
    );
}

fn clone_img(img: &Image) -> Image {
    Image { w: img.w, h: img.h, rgba: img.rgba.clone() }
}

// Silence unused constant warnings if a texture id is only used by the session.
#[allow(dead_code)]
fn _tex_ids() -> u8 {
    TEX_PROPS + TEX_FONT + TEX_TILE + TEX_ARCH + TEX_FAR + TEX_NEAR + TEX_MIST
}
